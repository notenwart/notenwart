// SPDX-License-Identifier: AGPL-3.0-or-later
//! Printed parts lent.

use notenwart_core::loans::Details;
use sqlx::{PgConnection, Result};
use uuid::Uuid;

use crate::db::{At, ask};

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Loan {
    pub id: Uuid,
    pub work: Uuid,
    pub title: String,
    pub item: String,
    pub quantity: i32,
    pub borrower: Option<Uuid>,
    /// The name as it was then.
    pub borrower_name: String,
    pub lent_on: String,
    pub due_on: Option<String>,
    pub returned_on: Option<String>,
    pub note: Option<String>,
}

/// Which loans of a library.
#[derive(Debug, Clone, Copy, Default)]
pub struct Which {
    pub id: Option<Uuid>,
    pub work: Option<Uuid>,
    pub borrower: Option<Uuid>,
    /// Those returned, too.
    pub returned: bool,
}

/// Open ones first, the longest out on top.
pub async fn list(db: impl Into<At<'_>>, organisation: Uuid, which: Which) -> Result<Vec<Loan>> {
    ask!(
        rows Loan,
        db,
        r#"SELECT l.id, l.work, w.title, l.item, l.quantity, l.borrower, l.borrower_name,
                  to_char(l.lent_on, 'YYYY-MM-DD') AS "lent_on!", to_char(l.due_on, 'YYYY-MM-DD') AS due_on,
                  to_char(l.returned_on, 'YYYY-MM-DD') AS returned_on, l.note
           FROM notenwart.loans l JOIN notenwart.works w ON w.id = l.work
           WHERE l.organisation = $1 AND ($2::uuid IS NULL OR l.id = $2) AND ($3::uuid IS NULL OR l.work = $3)
             AND ($4::uuid IS NULL OR l.borrower = $4) AND ($5 OR l.returned_on IS NULL)
           ORDER BY l.returned_on IS NOT NULL, l.lent_on, lower(w.title), l.created_at"#,
        organisation,
        which.id,
        which.work,
        which.borrower,
        which.returned
    )
}

/// `name` is the one of the account, or what was written.
pub async fn insert(
    db: impl Into<At<'_>>,
    organisation: Uuid,
    work: Uuid,
    details: &Details,
    name: &str,
) -> Result<Uuid> {
    ask!(
        only _,
        db,
        "INSERT INTO notenwart.loans (organisation, work, item, quantity, borrower, borrower_name, lent_on, due_on,
             returned_on, note)
         VALUES ($1, $2, $3, $4, $5, $6, coalesce($7::text::date, current_date), $8::text::date, $9::text::date, $10)
         RETURNING id",
        organisation,
        work,
        details.item,
        details.quantity,
        details.borrower,
        name,
        details.lent_on,
        details.due_on,
        details.returned_on,
        details.note
    )
}

/// Writes a loan anew. Another day or borrower is reminded anew.
pub async fn update(db: impl Into<At<'_>>, id: Uuid, details: &Details, name: &str) -> Result<bool> {
    let done = ask!(
        done,
        db,
        "UPDATE notenwart.loans SET item = $2, quantity = $3, borrower = $4, borrower_name = $5,
             lent_on = coalesce($6::text::date, lent_on), due_on = $7::text::date, returned_on = $8::text::date, note = $9,
             reminded_at = CASE WHEN (due_on, borrower) IS NOT DISTINCT FROM ($7::text::date, $4) THEN reminded_at END,
             overdue_reminded_at =
                 CASE WHEN (due_on, borrower) IS NOT DISTINCT FROM ($7::text::date, $4) THEN overdue_reminded_at END
         WHERE id = $1",
        id,
        details.item,
        details.quantity,
        details.borrower,
        name,
        details.lent_on,
        details.due_on,
        details.returned_on,
        details.note
    )?;
    Ok(done > 0)
}

pub async fn remove(db: impl Into<At<'_>>, id: Uuid) -> Result<()> {
    ask!(done, db, "DELETE FROM notenwart.loans WHERE id = $1", id)?;
    Ok(())
}

/// Whether something of a work is out.
pub async fn is_lent(db: impl Into<At<'_>>, work: Uuid) -> Result<bool> {
    ask!(
        only _,
        db,
        r#"SELECT EXISTS (SELECT FROM notenwart.loans WHERE work = $1 AND returned_on IS NULL) AS "is_lent!""#,
        work
    )
}

/// A loan whose borrower is to be told now.
#[derive(Debug, Clone)]
pub struct Due {
    pub id: Uuid,
    pub borrower: Uuid,
    pub title: String,
    pub item: String,
    pub due_on: String,
    pub overdue: bool,
}

/// Takes the next loan to remind of, for good once the transaction is: the day before it is due, and once more when that
/// day has passed.
pub async fn next_due(db: &mut PgConnection) -> Result<Option<Due>> {
    sqlx::query_as!(
        Due,
        r#"UPDATE notenwart.loans l
           SET reminded_at = coalesce(reminded_at, now()),
               overdue_reminded_at = CASE WHEN due_on < current_date THEN now() END
           FROM notenwart.works w
           WHERE w.id = l.work AND l.id = (
               SELECT id FROM notenwart.loans
               WHERE returned_on IS NULL AND borrower IS NOT NULL
                 AND ((reminded_at IS NULL AND due_on <= current_date + 1)
                   OR (overdue_reminded_at IS NULL AND due_on < current_date))
               ORDER BY due_on, id LIMIT 1 FOR UPDATE SKIP LOCKED)
           RETURNING l.id, l.borrower AS "borrower!", w.title, l.item, to_char(l.due_on, 'YYYY-MM-DD') AS "due_on!",
                     l.due_on < current_date AS "overdue!""#
    )
    .fetch_optional(db)
    .await
}
