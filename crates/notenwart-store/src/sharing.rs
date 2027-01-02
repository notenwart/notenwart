// SPDX-License-Identifier: AGPL-3.0-or-later
//! Who sees which part. For what notenwart answers itself the view `visible_parts` says it, as of now; what the groups of
//! the space and the audiences of its documents have to be is read here at once for a whole library ([`wanted`]).

use std::collections::BTreeMap;

use sqlx::{PgConnection, PgExecutor, PgPool, Result};
use uuid::Uuid;

use crate::db::{At, ask};

/// A part someone sees, with the ensemble through which.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Visible {
    pub ensemble: Uuid,
    pub work: Uuid,
    pub title: String,
    pub composer: Option<String>,
    pub arranger: Option<String>,
    pub part: Uuid,
    pub label: String,
    pub pages: i32,
    /// When its PDF was made, as in RFC 3339.
    pub updated_at: String,
    /// When something was last written on it that they see, as in RFC 3339.
    pub marked_at: Option<String>,
}

/// The parts an account sees through its ensembles, by title and in the order of the instruments; `leads`: whether its
/// role lets it lead.
pub async fn visible(db: impl Into<At<'_>>, organisation: Uuid, account: Uuid, leads: bool) -> Result<Vec<Visible>> {
    ask!(
        rows Visible,
        db,
        r#"SELECT v.ensemble AS "ensemble!", w.id AS work, w.title, w.composer, w.arranger, p.id AS part, p.label,
                  cardinality(p.pages) AS "pages!",
                  to_char(p.updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.US"Z"') AS "updated_at!",
                  to_char(greatest(
                      (SELECT a.updated_at FROM notenwart.annotations a WHERE a.account = v.account AND a.part = p.id),
                      (SELECT s.updated_at FROM notenwart.shared_annotations s
                       WHERE s.ensemble = v.ensemble AND s.part = p.id)
                  ) AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.US"Z"') AS marked_at
           FROM notenwart.visible_parts v JOIN notenwart.parts p ON p.id = v.part
                JOIN notenwart.works w ON w.id = p.work
                LEFT JOIN notenwart.instruments i ON i.id = p.instrument
                LEFT JOIN notenwart.instrument_families f ON f.id = i.family
           WHERE w.organisation = $1 AND v.account = $2 AND (v.plays OR (v.leads AND $3))
           ORDER BY lower(w.title), w.created_at, w.id, f.sort NULLS FIRST, i.sort, lower(i.name),
                    p.number NULLS FIRST, lower(p.label)"#
        / r#"SELECT v.ensemble, w.id AS work, w.title, w.composer, w.arranger, p.id AS part, p.label,
                  cardinality(p.pages) AS pages, p.updated_at,
                  (SELECT max(m.updated_at) FROM (
                      SELECT a.updated_at FROM annotations a WHERE a.account = v.account AND a.part = p.id
                      UNION ALL
                      SELECT s.updated_at FROM shared_annotations s WHERE s.ensemble = v.ensemble AND s.part = p.id
                  ) m) AS marked_at
           FROM visible_parts v JOIN parts p ON p.id = v.part JOIN works w ON w.id = p.work
                LEFT JOIN instruments i ON i.id = p.instrument
                LEFT JOIN instrument_families f ON f.id = i.family
           WHERE w.organisation = $1 AND v.account = $2 AND (v.plays OR (v.leads AND $3))
           ORDER BY lower(w.title), w.created_at, w.id, f.sort NULLS FIRST, i.sort, lower(i.name),
                    p.number NULLS FIRST, lower(p.label)"#,
        organisation,
        account,
        leads
    )
}

/// Whether an account sees a part.
pub async fn sees_part(db: impl Into<At<'_>>, account: Uuid, leads: bool, part: Uuid) -> Result<bool> {
    ask!(
        only _,
        db,
        r#"SELECT EXISTS (SELECT FROM notenwart.visible_parts
                          WHERE account = $1 AND part = $3 AND (plays OR (leads AND $2))) AS "sees!""#,
        account,
        leads,
        part
    )
}

/// Whether an account sees any part of a work.
pub async fn sees_work(db: impl Into<At<'_>>, account: Uuid, leads: bool, work: Uuid) -> Result<bool> {
    ask!(
        only _,
        db,
        r#"SELECT EXISTS (SELECT FROM notenwart.visible_parts
                          WHERE account = $1 AND work = $3 AND (plays OR (leads AND $2))) AS "sees!""#,
        account,
        leads,
        work
    )
}

/// Those of the works that an ensemble plays which an account leads.
pub async fn led_works(db: impl Into<At<'_>>, account: Uuid, works: &[Uuid]) -> Result<Vec<Uuid>> {
    ask!(
        values _,
        db,
        "SELECT DISTINCT w.work FROM notenwart.ensemble_works w JOIN notenwart.ensemble_members m USING (ensemble)
         WHERE m.account = $1 AND m.leads AND w.work = ANY ($2)",
        account,
        works
    )
}

/// One more part for one member of an ensemble.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Granted {
    pub account: Uuid,
    pub part: Uuid,
    pub label: String,
    pub work: Uuid,
    pub title: String,
}

pub async fn grants(db: impl PgExecutor<'_>, ensemble: Uuid) -> Result<Vec<Granted>> {
    sqlx::query_as!(
        Granted,
        "SELECT g.account, g.part, p.label, w.id AS work, w.title
         FROM notenwart.part_grants g JOIN notenwart.parts p ON p.id = g.part JOIN notenwart.works w ON w.id = p.work
         WHERE g.ensemble = $1 ORDER BY lower(w.title), lower(p.label)",
        ensemble
    )
    .fetch_all(db)
    .await
}

/// Grants a part of a work the ensemble plays to someone in it. Whether both are so.
pub async fn grant(db: impl PgExecutor<'_>, ensemble: Uuid, account: Uuid, part: Uuid, by: Uuid) -> Result<bool> {
    let granted = sqlx::query!(
        "INSERT INTO notenwart.part_grants (ensemble, account, part, granted_by)
         SELECT m.ensemble, m.account, p.id, $4
         FROM notenwart.ensemble_members m JOIN notenwart.ensemble_works w ON w.ensemble = m.ensemble
              JOIN notenwart.parts p ON p.work = w.work
         WHERE m.ensemble = $1 AND m.account = $2 AND p.id = $3
         ON CONFLICT (ensemble, account, part) DO UPDATE SET granted_by = excluded.granted_by",
        ensemble,
        account,
        part,
        by
    );
    Ok(granted.execute(db).await?.rows_affected() > 0)
}

/// Whether there was such a grant.
pub async fn take_back(db: impl PgExecutor<'_>, ensemble: Uuid, account: Uuid, part: Uuid) -> Result<bool> {
    let taken = sqlx::query!(
        "DELETE FROM notenwart.part_grants WHERE ensemble = $1 AND account = $2 AND part = $3",
        ensemble,
        account,
        part
    );
    Ok(taken.execute(db).await?.rows_affected() > 0)
}

/// Whom something is shown to in the space: those who lead an ensemble (no instrument), or play an instrument there with
/// a number or without one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Key {
    pub ensemble: Uuid,
    pub instrument: Option<Uuid>,
    pub number: Option<i16>,
}

/// Someone who belongs into a group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seat {
    pub key: Key,
    pub account: Uuid,
    /// What to call the group.
    pub ensemble_name: String,
    pub instrument_name: Option<String>,
}

/// A document of a work, and whom it is for. One that is there several times is for all of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub document: String,
    /// The ensembles that play the work.
    pub ensembles: Vec<Uuid>,
    /// Of a part; a source is for those who lead alone.
    pub instrument: Option<Uuid>,
    pub number: Option<i16>,
    /// To whom it was granted besides.
    pub accounts: Vec<Uuid>,
}

/// A group there is in the space.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub key: Key,
    pub space_group: String,
}

/// What a library wants to be shown to whom, as of one moment.
#[derive(Debug, Clone, Default)]
pub struct Wanted {
    pub seats: Vec<Seat>,
    pub shown: Vec<Shown>,
    pub groups: Vec<Group>,
    /// Documents that belong into the bin, and whether they were put there.
    pub binned: BTreeMap<String, bool>,
}

pub async fn wanted(db: &PgPool, organisation: Uuid) -> Result<Wanted> {
    let mut tx = db.begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY").await?;
    let wanted = Wanted {
        seats: seats(&mut tx, organisation).await?,
        shown: shown(&mut tx, organisation).await?,
        groups: groups(&mut tx, organisation).await?,
        binned: binned(&mut tx, organisation).await?,
    };
    tx.commit().await?;
    Ok(wanted)
}

/// Documents that belong into the bin as of now, and whether they were put there.
pub async fn binned_now(db: &PgPool, organisation: Uuid) -> Result<BTreeMap<String, bool>> {
    binned(&mut *db.acquire().await?, organisation).await
}

async fn binned(db: &mut PgConnection, organisation: Uuid) -> Result<BTreeMap<String, bool>> {
    let rows = sqlx::query!("SELECT document, is_there FROM notenwart.binned WHERE organisation = $1", organisation)
        .fetch_all(db)
        .await?;
    Ok(rows.into_iter().map(|row| (row.document, row.is_there)).collect())
}

async fn seats(db: &mut PgConnection, organisation: Uuid) -> Result<Vec<Seat>> {
    let rows = sqlx::query!(
        r#"SELECT m.account AS "account!", m.ensemble AS "ensemble!", e.name AS "ensemble_name!",
                  o.instrument AS "instrument?", o.number AS "number?", i.name AS "instrument_name?"
           FROM notenwart.ensemble_members m JOIN notenwart.ensembles e ON e.id = m.ensemble
                JOIN notenwart.ensemble_member_plays o ON o.ensemble = m.ensemble AND o.account = m.account
                JOIN notenwart.instruments i ON i.id = o.instrument
           WHERE e.organisation = $1
           UNION ALL
           SELECT m.account, m.ensemble, e.name, NULL, NULL, NULL
           FROM notenwart.ensemble_members m JOIN notenwart.ensembles e ON e.id = m.ensemble
           WHERE e.organisation = $1 AND m.leads"#,
        organisation
    )
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| Seat {
            key: Key { ensemble: row.ensemble, instrument: row.instrument, number: row.number },
            account: row.account,
            ensemble_name: row.ensemble_name,
            instrument_name: row.instrument_name,
        })
        .collect())
}

async fn shown(db: &mut PgConnection, organisation: Uuid) -> Result<Vec<Shown>> {
    sqlx::query_as!(
        Shown,
        r#"SELECT p.document AS "document!", p.instrument, p.number,
                  ARRAY(SELECT e.ensemble FROM notenwart.ensemble_works e WHERE e.work = p.work) AS "ensembles!",
                  ARRAY(SELECT DISTINCT g.account FROM notenwart.part_grants g
                        JOIN notenwart.ensemble_works e ON e.ensemble = g.ensemble AND e.work = p.work
                        WHERE g.part = p.id) AS "accounts!"
           FROM notenwart.parts p JOIN notenwart.works w ON w.id = p.work WHERE w.organisation = $1
           UNION ALL
           -- The same file for two works is one document.
           SELECT s.document, NULL, NULL,
                  coalesce(array_agg(DISTINCT e.ensemble) FILTER (WHERE e.ensemble IS NOT NULL), '{}'), '{}'
           FROM notenwart.sources s JOIN notenwart.works w ON w.id = s.work
                LEFT JOIN notenwart.ensemble_works e ON e.work = s.work
           WHERE w.organisation = $1 GROUP BY s.document
           UNION ALL
           -- Whoever sees any part of a work hears its recordings; those who lead also while it has none.
           SELECT r.document, p.instrument, p.number,
                  ARRAY(SELECT e.ensemble FROM notenwart.ensemble_works e WHERE e.work = r.work),
                  ARRAY(SELECT DISTINCT g.account FROM notenwart.part_grants g
                        JOIN notenwart.ensemble_works e ON e.ensemble = g.ensemble AND e.work = r.work
                        WHERE g.part = p.id)
           FROM notenwart.recordings r JOIN notenwart.works w ON w.id = r.work
                LEFT JOIN notenwart.parts p ON p.work = r.work
           WHERE w.organisation = $1"#,
        organisation
    )
    .fetch_all(db)
    .await
}

async fn groups(db: &mut PgConnection, organisation: Uuid) -> Result<Vec<Group>> {
    let rows = sqlx::query!(
        "SELECT space_group, ensemble, instrument, number FROM notenwart.ensemble_groups WHERE organisation = $1",
        organisation
    )
    .fetch_all(db)
    .await?;
    let group = |key, space_group| Group { key, space_group };
    Ok(rows
        .into_iter()
        .map(|row| {
            group(Key { ensemble: row.ensemble, instrument: row.instrument, number: row.number }, row.space_group)
        })
        .collect())
}

/// Notes which group of the space stands for a key.
pub async fn insert_group(db: impl PgExecutor<'_>, organisation: Uuid, key: Key, space_group: &str) -> Result<()> {
    sqlx::query!(
        "INSERT INTO notenwart.ensemble_groups (organisation, ensemble, instrument, number, space_group)
         VALUES ($1, $2, $3, $4, $5)",
        organisation,
        key.ensemble,
        key.instrument,
        key.number,
        space_group
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn remove_groups(db: impl PgExecutor<'_>, space_groups: &[String]) -> Result<()> {
    sqlx::query!("DELETE FROM notenwart.ensemble_groups WHERE space_group = ANY ($1)", space_groups)
        .execute(db)
        .await?;
    Ok(())
}

/// Notes documents that belong into the bin – those of them nothing names any more – and returns these.
pub async fn bin(db: impl Into<At<'_>>, organisation: Uuid, documents: &[String]) -> Result<Vec<String>> {
    ask!(
        values _,
        db,
        "INSERT INTO notenwart.binned (organisation, document)
         SELECT DISTINCT $1::uuid, d FROM unnest($2::text[]) AS d
         WHERE NOT EXISTS (SELECT FROM notenwart.sources WHERE document = d)
           AND NOT EXISTS (SELECT FROM notenwart.parts WHERE document = d)
           AND NOT EXISTS (SELECT FROM notenwart.recordings WHERE document = d)
         ON CONFLICT (document) DO UPDATE SET since = now(), is_there = false RETURNING document"
        / "INSERT INTO binned (organisation, document)
           SELECT DISTINCT $1, d.value FROM json_each($2) d
           WHERE NOT EXISTS (SELECT FROM sources WHERE document = d.value)
             AND NOT EXISTS (SELECT FROM parts WHERE document = d.value)
             AND NOT EXISTS (SELECT FROM recordings WHERE document = d.value)
           ON CONFLICT (document) DO UPDATE SET since = now(), is_there = false RETURNING document",
        organisation,
        documents
    )
}

/// Notes that documents are in the bin.
pub async fn are_binned(db: impl Into<At<'_>>, documents: &[String]) -> Result<()> {
    ask!(
        done,
        db,
        "UPDATE notenwart.binned SET is_there = true WHERE document = ANY ($1)"
            / "UPDATE binned SET is_there = true WHERE document IN (SELECT value FROM json_each($1))",
        documents
    )?;
    Ok(())
}

/// Forgets that documents belong into the bin.
pub async fn unbin(db: impl Into<At<'_>>, documents: &[String]) -> Result<()> {
    ask!(
        done,
        db,
        "DELETE FROM notenwart.binned WHERE document = ANY ($1)"
            / "DELETE FROM binned WHERE document IN (SELECT value FROM json_each($1))",
        documents
    )?;
    Ok(())
}

/// The documents of an organisation nothing names any more that are not in the bin yet.
pub async fn to_be_binned(db: impl Into<At<'_>>, organisation: Uuid) -> Result<Vec<String>> {
    ask!(
        values _,
        db,
        "SELECT document FROM notenwart.binned WHERE organisation = $1 AND NOT is_there",
        organisation
    )
}

/// What has been in the bin of an organisation for so many days.
pub async fn long_binned(db: impl Into<At<'_>>, organisation: Uuid, days: i32) -> Result<Vec<String>> {
    ask!(
        values _,
        db,
        "SELECT document FROM notenwart.binned WHERE organisation = $1 AND is_there
           AND since < now() - make_interval(days => $2)"
        / "SELECT document FROM binned WHERE organisation = $1 AND is_there
             AND since < strftime('%Y-%m-%dT%H:%M:%f000Z', 'now', '-' || $2 || ' days')",
        organisation,
        days
    )
}
