// SPDX-License-Identifier: AGPL-3.0-or-later
//! What people write on parts: for themselves, and for an ensemble. Whoever writes says what they wrote on: if it has
//! changed since, nothing is written, and they look again.

use serde_json::Value;
use sqlx::Result;
use uuid::Uuid;

use crate::db::{At, ask};

/// Strokes by page, and since when they are as they are.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Marked {
    #[sqlx(json)]
    pub pages: Value,
    /// As in RFC 3339.
    pub updated_at: String,
}

/// What is shared on a part in one ensemble.
#[derive(Debug, Clone)]
pub struct Shared {
    pub ensemble: Uuid,
    pub name: String,
    /// Whether whoever asks may change it.
    pub edits: bool,
    /// None as long as nobody wrote anything.
    pub marked: Option<Marked>,
}

pub async fn own(db: impl Into<At<'_>>, account: Uuid, part: Uuid) -> Result<Option<Marked>> {
    ask!(
        row Marked,
        db,
        r#"SELECT pages, to_char(updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.US"Z"') AS "updated_at!"
           FROM notenwart.annotations WHERE account = $1 AND part = $2"#,
        account,
        part
    )
}

/// Writes an account's own; `since` is the `updated_at` of what was there. None if it has changed.
pub async fn write_own(
    db: impl Into<At<'_>>,
    account: Uuid,
    part: Uuid,
    pages: &Value,
    since: Option<&str>,
) -> Result<Option<String>> {
    ask!(
        value _,
        db,
        r#"INSERT INTO notenwart.annotations AS a (account, part, pages) VALUES ($1, $2, $3)
           ON CONFLICT (account, part) DO UPDATE
           SET pages = excluded.pages, updated_at = greatest(now(), a.updated_at + interval '1 microsecond')
           WHERE to_char(a.updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.US"Z"') = $4
           RETURNING to_char(updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.US"Z"') AS "at!""#
        / r#"INSERT INTO annotations AS a (account, part, pages) VALUES ($1, $2, $3)
           ON CONFLICT (account, part) DO UPDATE SET pages = excluded.pages, updated_at = max(now(), substr(a.updated_at, 1, 20) || printf('%06dZ', substr(a.updated_at, 21, 6) + 1))
           WHERE a.updated_at = $4 RETURNING updated_at"#,
        account,
        part,
        pages,
        since
    )
}

/// What an account wrote for itself in a library goes.
pub async fn forget(db: impl Into<At<'_>>, organisation: Uuid, account: Uuid) -> Result<()> {
    ask!(
        done,
        db,
        "DELETE FROM notenwart.annotations a USING notenwart.parts p, notenwart.works w
         WHERE p.id = a.part AND w.id = p.work AND w.organisation = $1 AND a.account = $2"
            / "DELETE FROM annotations WHERE account = $2 AND part IN (
               SELECT p.id FROM parts p JOIN works w ON w.id = p.work WHERE w.organisation = $1)",
        organisation,
        account
    )?;
    Ok(())
}

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    name: String,
    edits: bool,
    #[sqlx(json(nullable))]
    pages: Option<Value>,
    updated_at: Option<String>,
}

/// The ensembles through which an account sees a part – the staff every one that plays its work –, by name. `leads`:
/// whether its role lets it lead.
pub async fn shared(db: impl Into<At<'_>>, account: Uuid, staff: bool, leads: bool, part: Uuid) -> Result<Vec<Shared>> {
    let rows = ask!(
        rows Row,
        db,
        r#"SELECT e.id, e.name, ($3 OR (coalesce(v.leads, false) AND $4)) AS "edits!", s.pages AS "pages?",
                  to_char(s.updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.US"Z"') AS updated_at
           FROM notenwart.parts p JOIN notenwart.ensemble_works w ON w.work = p.work
                JOIN notenwart.ensembles e ON e.id = w.ensemble
                LEFT JOIN notenwart.visible_parts v ON v.ensemble = e.id AND v.part = p.id AND v.account = $1
                LEFT JOIN notenwart.shared_annotations s ON s.ensemble = e.id AND s.part = p.id
           WHERE p.id = $2 AND ($3 OR v.plays OR (v.leads AND $4)) ORDER BY lower(e.name)"#,
        account,
        part,
        staff,
        leads
    )?;
    let shared = rows.into_iter().map(|row| Shared {
        ensemble: row.id,
        name: row.name,
        edits: row.edits,
        marked: row.pages.zip(row.updated_at).map(|(pages, updated_at)| Marked { pages, updated_at }),
    });
    Ok(shared.collect())
}

/// Writes for everyone who plays a part in an ensemble, as [`write_own`].
pub async fn write_shared(
    db: impl Into<At<'_>>,
    ensemble: Uuid,
    part: Uuid,
    account: Uuid,
    pages: &Value,
    since: Option<&str>,
) -> Result<Option<String>> {
    ask!(
        value _,
        db,
        r#"INSERT INTO notenwart.shared_annotations AS a (ensemble, part, pages, updated_by) VALUES ($1, $2, $3, $4)
           ON CONFLICT (ensemble, part) DO UPDATE
           SET pages = excluded.pages, updated_by = excluded.updated_by,
               updated_at = greatest(now(), a.updated_at + interval '1 microsecond')
           WHERE to_char(a.updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.US"Z"') = $5
           RETURNING to_char(updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.US"Z"') AS "at!""#
        / r#"INSERT INTO shared_annotations AS a (ensemble, part, pages, updated_by) VALUES ($1, $2, $3, $4)
           ON CONFLICT (ensemble, part) DO UPDATE
           SET pages = excluded.pages, updated_by = excluded.updated_by, updated_at = max(now(), substr(a.updated_at, 1, 20) || printf('%06dZ', substr(a.updated_at, 21, 6) + 1))
           WHERE a.updated_at = $5 RETURNING updated_at"#,
        ensemble,
        part,
        pages,
        account,
        since
    )
}
