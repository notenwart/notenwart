// SPDX-License-Identifier: AGPL-3.0-or-later
//! One way to ask either database: PostgreSQL on a server, SQLite on one device.
//!
//! A query is written once, for PostgreSQL, where sqlx checks it when it is compiled. SQLite gets the same text with what
//! the two write differently put in its words ([`in_sqlite`]), or a text of its own after a `/` where that is not enough.
//! These are not checked before they run: whatever works on a device has a test on both databases.

use serde_json::{Value, json};
use sqlx::{
    PgConnection, PgPool, Postgres, Result, Sqlite, SqliteConnection, SqlitePool, Transaction,
    encode::{Encode, IsNull},
    error::BoxDynError,
    pool::PoolConnection,
    sqlite::{SqliteArgumentsBuffer, SqliteTypeInfo},
};
use uuid::Uuid;

/// Where the tables are.
#[derive(Debug, Clone)]
pub enum Db {
    Postgres(PgPool),
    Sqlite(SqlitePool),
}

impl Db {
    pub async fn begin(&self) -> Result<Tx> {
        Ok(match self {
            Db::Postgres(pool) => Tx::Postgres(pool.begin().await?),
            // At once the one that writes: a transaction that reads first could not go on if another one wrote since.
            Db::Sqlite(pool) => Tx::Sqlite(pool.begin_with("BEGIN IMMEDIATE").await?),
        })
    }

    /// The server's database, for what there is on a server alone.
    pub fn server(&self) -> Option<&PgPool> {
        match self {
            Db::Postgres(pool) => Some(pool),
            Db::Sqlite(_) => None,
        }
    }

    pub async fn close(&self) {
        match self {
            Db::Postgres(pool) => pool.close().await,
            Db::Sqlite(pool) => pool.close().await,
        }
    }
}

impl From<PgPool> for Db {
    fn from(pool: PgPool) -> Self {
        Db::Postgres(pool)
    }
}

impl From<SqlitePool> for Db {
    fn from(pool: SqlitePool) -> Self {
        Db::Sqlite(pool)
    }
}

/// What happens together or not at all. Dropped, it did not happen.
#[derive(Debug)]
pub enum Tx {
    Postgres(Transaction<'static, Postgres>),
    Sqlite(Transaction<'static, Sqlite>),
}

impl Tx {
    pub async fn commit(self) -> Result<()> {
        match self {
            Tx::Postgres(tx) => tx.commit().await,
            Tx::Sqlite(tx) => tx.commit().await,
        }
    }

    /// As [`Db::server`].
    pub fn server(&mut self) -> Option<&mut PgConnection> {
        match self {
            Tx::Postgres(tx) => Some(tx),
            Tx::Sqlite(_) => None,
        }
    }
}

/// Where a query runs: by itself, or within a transaction.
#[derive(Debug)]
pub enum At<'a> {
    Db(&'a Db),
    Tx(&'a mut Tx),
}

impl<'a> From<&'a Db> for At<'a> {
    fn from(db: &'a Db) -> Self {
        At::Db(db)
    }
}

impl<'a> From<&'a mut Tx> for At<'a> {
    fn from(tx: &'a mut Tx) -> Self {
        At::Tx(tx)
    }
}

impl<'a> At<'a> {
    /// Whether this is SQLite.
    pub(crate) fn is_on_device(&self) -> bool {
        matches!(self, At::Db(Db::Sqlite(_)) | At::Tx(Tx::Sqlite(_)))
    }

    pub(crate) async fn connect(self) -> Result<Connected<'a>> {
        Ok(match self {
            At::Db(Db::Postgres(pool)) => Connected::Postgres(pool.acquire().await?),
            At::Db(Db::Sqlite(pool)) => Connected::Sqlite(pool.acquire().await?),
            At::Tx(Tx::Postgres(tx)) => Connected::InPostgres(tx),
            At::Tx(Tx::Sqlite(tx)) => Connected::InSqlite(tx),
        })
    }
}

/// A connection of a pool, or the one of a transaction.
pub(crate) enum Connected<'a> {
    Postgres(PoolConnection<Postgres>),
    InPostgres(&'a mut PgConnection),
    Sqlite(PoolConnection<Sqlite>),
    InSqlite(&'a mut SqliteConnection),
}

pub(crate) enum Either<'a> {
    Postgres(&'a mut PgConnection),
    Sqlite(&'a mut SqliteConnection),
}

impl Connected<'_> {
    pub(crate) fn either(&mut self) -> Either<'_> {
        match self {
            Connected::Postgres(connection) => Either::Postgres(connection),
            Connected::InPostgres(connection) => Either::Postgres(connection),
            Connected::Sqlite(connection) => Either::Sqlite(connection),
            Connected::InSqlite(connection) => Either::Sqlite(connection),
        }
    }
}

/// Asks both: `ask!(rows Work, db, "…", argument, …)`. First what comes back – `rows`, `row` (or none) and `one` of a
/// struct that derives `FromRow`, `values`, `value` (or none) and `only` of one column, and `done`, how many rows there
/// were –, then where, the query, after a `/` one of SQLite's own, and what goes into it.
macro_rules! ask {
    (rows $row:ty, $($rest:tt)+) => { $crate::db::ask!(@as $row, fetch_all, $($rest)+) };
    (row $row:ty, $($rest:tt)+) => { $crate::db::ask!(@as $row, fetch_optional, $($rest)+) };
    (one $row:ty, $($rest:tt)+) => { $crate::db::ask!(@as $row, fetch_one, $($rest)+) };
    (values $of:ty, $($rest:tt)+) => { $crate::db::ask!(@scalar $of, fetch_all, $($rest)+) };
    (value $of:ty, $($rest:tt)+) => { $crate::db::ask!(@scalar $of, fetch_optional, $($rest)+) };
    (only $of:ty, $($rest:tt)+) => { $crate::db::ask!(@scalar $of, fetch_one, $($rest)+) };
    (@as $row:ty, $fetch:ident, $db:expr, $sql:tt $(/ $lite:tt)? $(, $arg:expr)* $(,)?) => {{
        let mut connected = Into::<$crate::db::At<'_>>::into($db).connect().await?;
        match connected.either() {
            $crate::db::Either::Postgres(at) => sqlx::query_as!($row, $sql $(, $arg)*).$fetch(at).await,
            $crate::db::Either::Sqlite(at) => {
                let text = sqlx::AssertSqlSafe($crate::db::ask!(@text $sql $(/ $lite)?));
                let query = sqlx::query_as::<sqlx::Sqlite, $row>(text);
                $(let query = query.bind($crate::db::Give::give(&$arg));)*
                query.$fetch(at).await
            }
        }
    }};
    (@scalar $of:ty, $fetch:ident, $db:expr, $sql:tt $(/ $lite:tt)? $(, $arg:expr)* $(,)?) => {{
        let mut connected = Into::<$crate::db::At<'_>>::into($db).connect().await?;
        match connected.either() {
            $crate::db::Either::Postgres(at) => sqlx::query_scalar!($sql $(, $arg)*).$fetch(at).await,
            $crate::db::Either::Sqlite(at) => {
                let text = sqlx::AssertSqlSafe($crate::db::ask!(@text $sql $(/ $lite)?));
                let query = sqlx::query_scalar::<sqlx::Sqlite, $of>(text);
                $(let query = query.bind($crate::db::Give::give(&$arg));)*
                query.$fetch(at).await
            }
        }
    }};
    (done, $db:expr, $sql:tt $(/ $lite:tt)? $(, $arg:expr)* $(,)?) => {{
        let mut connected = Into::<$crate::db::At<'_>>::into($db).connect().await?;
        match connected.either() {
            $crate::db::Either::Postgres(at) => {
                sqlx::query!($sql $(, $arg)*).execute(at).await.map(|done| done.rows_affected())
            }
            $crate::db::Either::Sqlite(at) => {
                let text = sqlx::AssertSqlSafe($crate::db::ask!(@text $sql $(/ $lite)?));
                let query = sqlx::query(text);
                $(let query = query.bind($crate::db::Give::give(&$arg));)*
                query.execute(at).await.map(|done| done.rows_affected())
            }
        }
    }};
    (@text $sql:tt) => { $crate::db::in_sqlite($sql) };
    (@text $sql:tt / $lite:tt) => { $crate::db::in_sqlite($lite) };
}
pub(crate) use ask;

/// What goes into a query in SQLite: ids are their bytes, lists are JSON – of ids in hexadecimal, as `unhex` reads them.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Given {
    Null,
    Integer(i64),
    Real(f64),
    Text(String),
    Bytes(Vec<u8>),
}

impl sqlx::Type<Sqlite> for Given {
    fn type_info() -> SqliteTypeInfo {
        <String as sqlx::Type<Sqlite>>::type_info()
    }
}

impl Encode<'_, Sqlite> for Given {
    fn encode_by_ref(&self, to: &mut SqliteArgumentsBuffer) -> std::result::Result<IsNull, BoxDynError> {
        match self {
            Given::Null => Ok(IsNull::Yes),
            Given::Integer(value) => Encode::<Sqlite>::encode_by_ref(value, to),
            Given::Real(value) => Encode::<Sqlite>::encode_by_ref(value, to),
            Given::Text(value) => Encode::<Sqlite>::encode(value.clone(), to),
            Given::Bytes(value) => Encode::<Sqlite>::encode(value.clone(), to),
        }
    }
}

/// What can go into a query.
pub(crate) trait Give {
    fn give(&self) -> Given;
}

impl<T: Give + ?Sized> Give for &T {
    fn give(&self) -> Given {
        (**self).give()
    }
}

impl<T: Give> Give for Option<T> {
    fn give(&self) -> Given {
        self.as_ref().map_or(Given::Null, Give::give)
    }
}

macro_rules! given {
    ($($of:ty: $value:ident => $given:expr;)+) => {$(
        impl Give for $of {
            fn give(&self) -> Given {
                let $value = self;
                $given
            }
        }
    )+};
}

given! {
    str: text => Given::Text(text.to_owned());
    String: text => Given::Text(text.clone());
    bool: value => Given::Integer((*value).into());
    i16: value => Given::Integer((*value).into());
    i32: value => Given::Integer((*value).into());
    i64: value => Given::Integer(*value);
    f32: value => Given::Real((*value).into());
    Uuid: id => Given::Bytes(id.as_bytes().to_vec());
    [u8]: bytes => Given::Bytes(bytes.to_vec());
    Value: json => Given::Text(json.to_string());
    [String]: list => Given::Text(json!(list).to_string());
    Vec<String>: list => list.as_slice().give();
    Vec<i32>: list => Given::Text(json!(list).to_string());
    [Uuid]: ids => Given::Text(json!(ids.iter().map(|id| id.simple().to_string()).collect::<Vec<_>>()).to_string());
    Vec<Uuid>: ids => ids.as_slice().give();
}

/// This moment, as the tables in SQLite have it.
const NOW: &str = "strftime('%Y-%m-%dT%H:%M:%f000Z', 'now')";

/// A query for PostgreSQL in the words of SQLite: no schema, no casts, no marks of sqlx on the names of columns; moments and
/// days are text there already, lists are JSON, and `folded` compares letters as `lower` does.
pub(crate) fn in_sqlite(sql: &str) -> String {
    let mut text = sql.replace("notenwart.", "");
    for (from, to) in [
        ("!\"", "\""),
        ("?\"", "\""),
        ("now()", NOW),
        // A person's day, not that of Greenwich.
        ("current_date", "date('now', 'localtime')"),
        ("cardinality(", "json_array_length("),
        ("SELECT FROM", "SELECT 1 FROM"),
        // Whoever writes has the whole database.
        (" FOR UPDATE", ""),
    ] {
        text = text.replace(from, to);
    }
    // `to_char(moment AT TIME ZONE 'UTC', '…')` and `to_char(day, '…')`.
    while let Some(start) = text.find("to_char(") {
        let inner = start + "to_char(".len();
        let Some(comma) = text[inner..].find(", '").map(|at| inner + at) else { break };
        let Some(end) = text[comma + 3..].find("')").map(|at| comma + 3 + at + 2) else { break };
        let value = text[inner..comma].trim_end_matches(" AT TIME ZONE 'UTC'").to_owned();
        text.replace_range(start..end, &value);
    }
    while let Some(start) = text.find("lower(") {
        let Some(end) = text[start..].find(')').map(|at| start + at) else { break };
        let value = format!("{} COLLATE folded", &text[start + "lower(".len()..end]);
        text.replace_range(start..=end, &value);
    }
    // `= ANY ($1)` is asked for lists of ids alone.
    while let Some(start) = text.find("= ANY (") {
        let Some(end) = text[start..].find(')').map(|at| start + at) else { break };
        let list = format!("IN (SELECT unhex(value) FROM json_each({}))", &text[start + "= ANY (".len()..end]);
        text.replace_range(start..=end, &list);
    }
    while let Some(start) = text.find("::") {
        let rest = &text[start + 2..];
        let end = rest.find(|c: char| !c.is_ascii_alphanumeric() && c != '_').unwrap_or(rest.len());
        let end = if rest[end..].starts_with("[]") { end + 2 } else { end };
        text.replace_range(start..start + 2 + end, "");
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_query_in_the_words_of_sqlite() {
        let cases = [
            (r#"SELECT count(*) AS "count!" FROM notenwart.works"#, r#"SELECT count(*) AS "count" FROM works"#),
            (
                r#"SELECT to_char(w.updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.US"Z"') AS "at!", to_char(l.due_on, 'YYYY-MM-DD') AS due_on"#,
                r#"SELECT w.updated_at AS "at", l.due_on AS due_on"#,
            ),
            ("ORDER BY lower(w.title), lower(label)", "ORDER BY w.title COLLATE folded, label COLLATE folded"),
            ("id = ANY ($2) AND a", "id IN (SELECT unhex(value) FROM json_each($2)) AND a"),
            ("$3::text::date, $1::uuid, $2::text[])", "$3, $1, $2)"),
            ("EXISTS (SELECT FROM notenwart.parts)", "EXISTS (SELECT 1 FROM parts)"),
        ];
        for (postgres, sqlite) in cases {
            assert_eq!(in_sqlite(postgres), sqlite);
        }
    }

    #[test]
    fn what_goes_in() {
        let id = Uuid::from_bytes([0xab; 16]);
        assert_eq!(Some(id).give(), Given::Bytes(vec![0xab; 16]));
        assert_eq!(None::<i16>.give(), Given::Null);
        assert_eq!([id][..].give(), Given::Text(format!("[\"{}\"]", "ab".repeat(16))));
        assert_eq!(Some("a").give(), Given::Text("a".into()));
    }
}
