// SPDX-License-Identifier: AGPL-3.0-or-later
//! What people are not told yet. It is written down with what happened, and told by a job a little later. On one device there is nobody to
//! tell: nothing is written down there.

use sqlx::{PgConnection, PgExecutor, Result};
use uuid::Uuid;

use crate::Tx;

/// A new part, for every ensemble that plays its work.
pub async fn part_added(db: &mut Tx, part: Uuid, by: Uuid) -> Result<()> {
    let Some(db) = db.server() else { return Ok(()) };
    sqlx::query!(
        "INSERT INTO notenwart.news (kind, ensemble, part, by_whom)
         SELECT 'parts', e.ensemble, p.id, $2 FROM notenwart.parts p JOIN notenwart.ensemble_works e ON e.work = p.work
         WHERE p.id = $1
         ON CONFLICT (kind, ensemble, part, programme, recipient) DO UPDATE SET last = now(), by_whom = excluded.by_whom",
        part,
        by
    )
    .execute(db)
    .await?;
    Ok(())
}

/// The parts of works an ensemble has from now on.
pub async fn works_given(db: &mut Tx, ensemble: Uuid, works: &[Uuid], by: Uuid) -> Result<()> {
    let Some(db) = db.server() else { return Ok(()) };
    sqlx::query!(
        "INSERT INTO notenwart.news (kind, ensemble, part, by_whom)
         SELECT 'parts', $1, p.id, $3 FROM notenwart.parts p WHERE p.work = ANY ($2)
         ON CONFLICT (kind, ensemble, part, programme, recipient) DO UPDATE SET last = now(), by_whom = excluded.by_whom",
        ensemble,
        works,
        by
    )
    .execute(db)
    .await?;
    Ok(())
}

/// A part given to one person.
pub async fn part_granted(db: &mut Tx, ensemble: Uuid, account: Uuid, part: Uuid, by: Uuid) -> Result<()> {
    let Some(db) = db.server() else { return Ok(()) };
    sqlx::query!(
        "INSERT INTO notenwart.news (kind, ensemble, part, by_whom, recipient) VALUES ('parts', $1, $2, $3, $4)
         ON CONFLICT (kind, ensemble, part, programme, recipient) DO UPDATE SET last = now(), by_whom = excluded.by_whom",
        ensemble,
        part,
        by,
        account
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn programme_changed(db: &mut Tx, ensemble: Uuid, programme: Uuid, by: Uuid) -> Result<()> {
    changed(db, "programme", ensemble, None, Some(programme), by).await
}

/// Something new the leaders wrote on a part.
pub async fn marked(db: &mut Tx, ensemble: Uuid, part: Uuid, by: Uuid) -> Result<()> {
    changed(db, "markings", ensemble, Some(part), None, by).await
}

async fn changed(
    db: &mut Tx,
    kind: &str,
    ensemble: Uuid,
    part: Option<Uuid>,
    programme: Option<Uuid>,
    by: Uuid,
) -> Result<()> {
    let Some(db) = db.server() else { return Ok(()) };
    sqlx::query!(
        "INSERT INTO notenwart.news (kind, ensemble, part, programme, by_whom) VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (kind, ensemble, part, programme, recipient) DO UPDATE SET last = now(), by_whom = excluded.by_whom",
        kind,
        ensemble,
        part,
        programme,
        by
    )
    .execute(db)
    .await?;
    Ok(())
}

/// What is told at once.
#[derive(Debug, Clone)]
pub struct Batch {
    pub kind: String,
    pub ensemble: Uuid,
    pub ensemble_name: String,
    /// One programme or part; of new parts as many as there are.
    pub about: Uuid,
    ids: Vec<i64>,
}

/// Takes what is to be told next, for good once the transaction is: after five quiet minutes, or half an hour if it
/// goes on; what is written on a part every half hour at most.
pub async fn next(db: &mut PgConnection) -> Result<Option<Batch>> {
    let next = sqlx::query!(
        r#"SELECT n.kind, n.ensemble, coalesce(n.part, n.programme) AS "about!", e.name FROM notenwart.news n JOIN notenwart.ensembles e ON e.id = n.ensemble
           WHERE (n.first < now() - interval '30 minutes' OR n.last < now() - interval '5 minutes'
                  AND NOT EXISTS (SELECT FROM notenwart.news o WHERE n.kind = 'parts' AND o.kind = 'parts'
                                  AND o.ensemble = n.ensemble AND o.last >= now() - interval '5 minutes'))
             AND NOT EXISTS (SELECT FROM notenwart.shared_annotations a WHERE n.kind = 'markings'
                             AND a.ensemble = n.ensemble AND a.part = n.part
                             AND a.notified_at >= now() - interval '30 minutes')
           ORDER BY n.first, n.id LIMIT 1 FOR UPDATE OF n SKIP LOCKED"#
    );
    let Some(next) = next.fetch_optional(&mut *db).await? else { return Ok(None) };
    let ids = sqlx::query_scalar!(
        "SELECT id FROM notenwart.news WHERE kind = $1 AND ensemble = $2 AND (kind = 'parts' OR coalesce(part, programme) = $3) FOR UPDATE",
        next.kind,
        next.ensemble,
        next.about
    )
    .fetch_all(&mut *db)
    .await?;
    if next.kind == "markings" {
        sqlx::query!(
            "UPDATE notenwart.shared_annotations SET notified_at = now() WHERE ensemble = $1 AND part = $2",
            next.ensemble,
            next.about
        )
        .execute(db)
        .await?;
    }
    Ok(Some(Batch { kind: next.kind, ensemble: next.ensemble, ensemble_name: next.name, about: next.about, ids }))
}

/// Forgets what was told.
pub async fn told(db: impl PgExecutor<'_>, batch: &Batch) -> Result<()> {
    sqlx::query!("DELETE FROM notenwart.news WHERE id = ANY ($1)", &batch.ids).execute(db).await?;
    Ok(())
}

/// A part somebody plays.
#[derive(Debug, Clone)]
pub struct Played {
    pub account: Uuid,
    pub part: Uuid,
    pub label: String,
    pub title: String,
}

/// Who plays the parts of a batch as of now, by person and title. Whoever did it is left out.
pub async fn players(db: impl PgExecutor<'_>, batch: &Batch) -> Result<Vec<Played>> {
    sqlx::query_as!(
        Played,
        r#"SELECT v.account AS "account!", p.id AS part, p.label, w.title
           FROM notenwart.visible_parts v JOIN notenwart.parts p ON p.id = v.part JOIN notenwart.works w ON w.id = p.work
           WHERE v.ensemble = $2 AND v.plays AND EXISTS (
               SELECT FROM notenwart.news n WHERE n.id = ANY ($1) AND n.part = p.id
               AND n.by_whom IS DISTINCT FROM v.account AND (n.recipient IS NULL OR n.recipient = v.account))
           ORDER BY v.account, lower(w.title), w.id, p.number NULLS LAST, lower(p.label)"#,
        &batch.ids,
        batch.ensemble
    )
    .fetch_all(db)
    .await
}

/// A programme that is still to come, for one member.
#[derive(Debug, Clone)]
pub struct Concert {
    pub account: Uuid,
    pub name: String,
    pub date: Option<String>,
    pub time: Option<String>,
    pub venue: Option<String>,
}

/// Everyone in the ensemble of a changed programme, unless it is over. Whoever did it is left out.
pub async fn members(db: impl PgExecutor<'_>, batch: &Batch) -> Result<Vec<Concert>> {
    sqlx::query_as!(
        Concert,
        r#"SELECT m.account, p.name, to_char(p.date, 'YYYY-MM-DD') AS date, to_char(p.start_time, 'HH24:MI') AS time,
                  p.venue
           FROM notenwart.programmes p JOIN notenwart.ensemble_members m ON m.ensemble = p.ensemble
           WHERE p.id = $2 AND (p.date IS NULL OR p.date >= current_date)
             AND NOT EXISTS (SELECT FROM notenwart.news n WHERE n.id = ANY ($1) AND n.by_whom = m.account)
           ORDER BY m.account"#,
        &batch.ids,
        batch.about
    )
    .fetch_all(db)
    .await
}
