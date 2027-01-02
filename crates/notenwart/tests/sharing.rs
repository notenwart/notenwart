// SPDX-License-Identifier: AGPL-3.0-or-later
//! Who sees which part: what notenwart answers, at once, and what the space shows through aktujo's own interface, once the
//! job has run. Both have to be the same border, in every direction.

mod common;

use axum::http::StatusCode;
use common::{
    band::{Band, LABELS},
    page_widths, refused, sample_pdf, until,
};
use kernoid_platform::jobs::kernoid_jobs::NewJob;
use lopdf::Document;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, Executor, PgConnection};

const HANA: (&str, &[&str]) = ("hana", &["Horn 1", "Horn"]);
const HUGO: (&str, &[&str]) = ("hugo", &["Horn 1", "Horn 2", "Horn"]);
const LEA: (&str, &[&str]) = ("lea", &LABELS);
const TINA: (&str, &[&str]) = ("tina", &["Tuba"]);

#[tokio::test(flavor = "multi_thread")]
async fn everyone_sees_what_they_play_and_no_more() {
    let Some(mut band) = Band::new().await else { return };
    band.is_in_step(&[LEA, HANA, HUGO, TINA]).await;

    // The right pages, under a name of their own.
    let (_, headers, bytes) =
        band.running.file(&format!("/parts/{}/file", band.parts["Horn 1"]), &band.tokens["hana"]).await;
    assert_eq!(page_widths(&bytes), [100]);
    assert!(headers["content-disposition"].to_str().unwrap().contains("March"), "{headers:?}");
    // The file they were cut from is for whoever sees the work in full.
    let source = format!("/sources/{}/file", band.source);
    assert_eq!(band.running.file(&source, &band.tokens["lea"]).await.0, StatusCode::OK);
    let page = format!("/sources/{}/pages/1", band.source);
    assert_eq!(band.running.file(&page, &band.tokens["lea"]).await.0, StatusCode::OK);
    for (name, code, status) in
        [("otto", "unknown_source", StatusCode::NOT_FOUND), ("hana", "needs_leader", StatusCode::FORBIDDEN)]
    {
        for path in [&source, &page] {
            refused(&band.running.api("GET", path, &band.tokens[name], Value::Null).await, status, code);
        }
    }

    // A leader knows the works of their ensembles, and gives no other.
    let other = band.running.add("/works", &band.tokens["ada"], json!({"title": "Waltz"})).await;
    let (_, works) = band.running.api("GET", "/works", &band.tokens["lea"], Value::Null).await;
    assert_eq!(works.as_array().unwrap().iter().map(|w| &w["title"]).collect::<Vec<_>>(), ["March"]);
    let (_, all) = band.running.api("GET", "/works", &band.tokens["lib"], Value::Null).await;
    assert_eq!(all.as_array().unwrap().len(), 2);
    let works = format!("/ensembles/{}/works", band.ensemble);
    for given in [json!({"works": [other]}), json!({"works": [band.work, other]})] {
        let answer = band.running.api("POST", &works, &band.tokens["lea"], given).await;
        refused(&answer, StatusCode::NOT_FOUND, "unknown_work");
    }
    let known = band.running.api("POST", &works, &band.tokens["lea"], json!({"works": [band.work]})).await;
    assert_eq!(known.0, StatusCode::NO_CONTENT);
    band.end().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn whoever_plays_no_more_sees_no_more() {
    let Some(mut band) = Band::new().await else { return };
    band.is_in_step(&[LEA, HANA, HUGO, TINA]).await;
    // Leaders, first horn, every horn, first tuba.
    assert_eq!(band.groups().await, 4);

    // Another instrument, another number.
    band.member("hana", false, &[("Test tuba", None)]).await;
    band.member("hugo", false, &[("Test horn", Some(2))]).await;
    band.is_in_step(&[LEA, ("hana", &["Tuba"]), ("hugo", &["Horn 2", "Horn"]), TINA]).await;
    // Out of the ensemble.
    let hugo = format!("/ensembles/{}/members/{}", band.ensemble, band.ids["hugo"]);
    band.done("DELETE", &hugo, Value::Null).await;
    band.is_in_step(&[LEA, ("hana", &["Tuba"]), TINA]).await;
    // Out of the library, and in again.
    let tina = format!("/people/{}", band.ids["tina"]);
    band.done("DELETE", &tina, Value::Null).await;
    band.is_in_step(&[LEA, ("hana", &["Tuba"])]).await;
    let again = json!({"name": "Tina", "address": "tina@one.example", "role": "member"});
    band.done("POST", "/people", again).await;
    band.is_in_step(&[LEA, ("hana", &["Tuba"])]).await;
    // Leads no more, by role.
    let lea = format!("/people/{}", band.ids["lea"]);
    band.done("PATCH", &lea, json!({"role": "member"})).await;
    band.is_in_step(&[("hana", &["Tuba"])]).await;
    // A role given back does not make them lead.
    band.done("PATCH", &lea, json!({"role": "leader"})).await;
    band.is_in_step(&[("hana", &["Tuba"])]).await;
    band.member("lea", true, &[]).await;
    band.is_in_step(&[LEA, ("hana", &["Tuba"])]).await;

    // The part is of another instrument.
    let (_, work) = band.running.api("GET", &format!("/works/{}", band.work), &band.tokens["ada"], Value::Null).await;
    let tuba = work["parts"].as_array().unwrap().iter().find(|part| part["label"] == "Tuba").unwrap().clone();
    let cut = |instrument: &str| {
        json!({"source": band.source, "label": "Tuba", "instrument": instrument, "number": null,
            "pages": tuba["pages"]})
    };
    let path = format!("/parts/{}", band.parts["Tuba"]);
    band.done("PATCH", &path, cut(&band.instruments["Test horn"])).await;
    band.is_in_step(&[LEA]).await;
    let cut = json!({"source": band.source, "label": "Tuba", "instrument": band.instruments["Test tuba"],
        "number": null, "pages": tuba["pages"]});
    band.done("PATCH", &path, cut).await;
    band.is_in_step(&[LEA, ("hana", &["Tuba"])]).await;

    // The work leaves the repertoire, and comes back.
    let given = format!("/ensembles/{}/works/{}", band.ensemble, band.work);
    band.done("DELETE", &given, Value::Null).await;
    band.is_in_step(&[]).await;
    band.done("POST", &format!("/ensembles/{}/works", band.ensemble), json!({"works": [band.work]})).await;
    band.is_in_step(&[LEA, ("hana", &["Tuba"])]).await;
    // The ensemble goes, and its groups with it.
    band.done("DELETE", &format!("/ensembles/{}", band.ensemble), Value::Null).await;
    band.is_in_step(&[]).await;
    let mut db = band.place.database().await;
    until("the groups are gone", async || {
        let left: i64 =
            sqlx::query_scalar("SELECT count(*) FROM notenwart.ensemble_groups").fetch_one(&mut db).await.unwrap();
        left == 0
    })
    .await;
    drop(db);
    band.end().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_single_part_is_granted_and_taken_back() {
    let Some(mut band) = Band::new().await else { return };
    let grants = format!("/ensembles/{}/grants", band.ensemble);
    let score = |band: &Band, name: &str| format!("{grants}/{}/{}", band.ids[name], band.parts["Score"]);
    // Whoever leads the ensemble, or the staff.
    let (lea, hana, otto) = (&band.tokens["lea"], &band.tokens["hana"], &band.tokens["otto"]);
    let to_sam = score(&band, "sam");
    assert_eq!(band.running.api("PUT", &to_sam, lea, Value::Null).await.0, StatusCode::NO_CONTENT);
    assert_eq!(band.running.api("PUT", &to_sam, lea, Value::Null).await.0, StatusCode::NO_CONTENT, "twice is once");
    for token in [hana, otto] {
        for (method, path) in [("GET", &grants), ("PUT", &to_sam), ("DELETE", &to_sam)] {
            let (status, answer) = band.running.api(method, path, token, Value::Null).await;
            assert!([StatusCode::FORBIDDEN, StatusCode::NOT_FOUND].contains(&status), "{method}: {status} {answer}");
        }
    }
    // Only to who is in it, and only what it plays.
    let to_nora = band.running.api("PUT", &score(&band, "nora"), lea, Value::Null).await;
    refused(&to_nora, StatusCode::UNPROCESSABLE_ENTITY, "not_grantable");
    let ada = &band.tokens["ada"];
    let waltz = band.running.add("/works", ada, json!({"title": "Waltz"})).await;
    let (_, source) = band.running.upload(ada, &waltz, "waltz.pdf", sample_pdf(1)).await;
    let cut = json!({"source": source["id"], "label": "All", "pages": [1]});
    let part = band.running.add(&format!("/works/{waltz}/parts"), ada, cut).await;
    let unplayed = format!("{grants}/{}/{part}", band.ids["sam"]);
    let answer = band.running.api("PUT", &unplayed, lea, Value::Null).await;
    refused(&answer, StatusCode::UNPROCESSABLE_ENTITY, "not_grantable");
    band.done("DELETE", &format!("/works/{waltz}"), Value::Null).await;

    let (_, listed) = band.running.api("GET", &grants, &band.tokens["lea"], Value::Null).await;
    assert_eq!(listed.as_array().unwrap().len(), 1);
    assert_eq!((&listed[0]["label"], &listed[0]["title"]), (&json!("Score"), &json!("March")));
    let sam: (&str, &[&str]) = ("sam", &["Score"]);
    band.is_in_step(&[LEA, HANA, HUGO, TINA, sam]).await;

    band.done("DELETE", &to_sam, Value::Null).await;
    refused(
        &band.running.api("DELETE", &to_sam, &band.tokens["ada"], Value::Null).await,
        StatusCode::NOT_FOUND,
        "unknown_grant",
    );
    band.is_in_step(&[LEA, HANA, HUGO, TINA]).await;
    // It ends with being in the ensemble, for good.
    band.done("PUT", &to_sam, Value::Null).await;
    band.is_in_step(&[LEA, HANA, HUGO, TINA, sam]).await;
    let member = format!("/ensembles/{}/members/{}", band.ensemble, band.ids["sam"]);
    band.done("DELETE", &member, Value::Null).await;
    band.is_in_step(&[LEA, HANA, HUGO, TINA]).await;
    band.member("sam", false, &[]).await;
    band.is_in_step(&[LEA, HANA, HUGO, TINA]).await;
    // While the work is not played it shows nothing.
    band.done("PUT", &to_sam, Value::Null).await;
    band.done("DELETE", &format!("/ensembles/{}/works/{}", band.ensemble, band.work), Value::Null).await;
    band.is_in_step(&[]).await;
    band.end().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_changed_elsewhere_is_made_good() {
    let Some(mut band) = Band::new().await else { return };
    band.is_in_step(&[LEA, HANA, HUGO, TINA]).await;
    // Somebody of the staff shows a part to everyone through aktujo, and the tables change behind its back.
    let (document,): (String,) = sqlx::query_as("SELECT document FROM notenwart.parts WHERE label = 'Score'")
        .fetch_one(&mut band.db)
        .await
        .unwrap();
    let organisation = band.running.identity().account(band.running.account("ada@one.example").await).await.unwrap();
    let there = band.running.server.organisations().get(&organisation.tenant.to_string()).await.unwrap();
    let (space, id) = (band.space.parse().unwrap(), document.parse().unwrap());
    let everyone = aktujo_service::Audience { grants: [aktujo_service::Grant::to(aktujo_service::To::Space)].into() };
    let change = [(id, aktujo_service::Change::Audience(everyone))];
    let shown =
        tokio::task::spawn_blocking(move || there.lock().change(&space, &change).map_err(|r| r.error).map(drop));
    shown.await.unwrap().unwrap();
    assert!(band.is_shown("nora", &document).await);
    let gone = format!("DELETE FROM notenwart.ensemble_members WHERE account = '{}'", band.ids["tina"]);
    band.execute(&gone).await;

    let queue = band.running.server.kernoid().unwrap().queue().clone();
    queue.add_now(NewJob::new("notenwart.share", Value::Null)).await.unwrap();
    band.is_in_step(&[LEA, HANA, HUGO]).await;

    // After a start as well.
    let gone = format!("DELETE FROM notenwart.ensemble_members WHERE account = '{}'", band.ids["hugo"]);
    band.execute(&gone).await;
    band.running.server.stop().await.unwrap();
    band.running = band.place.start().await;
    band.is_in_step(&[LEA, HANA]).await;
    band.end().await;
}

/// A job that is held twice: where it has read the tables and made a group, and has shown nothing yet; and where it has
/// shown everything. It writes at both places, and there the database has it wait for a lock of this test's.
struct Held(PgConnection);

const WAITS: &str = "
    CREATE FUNCTION waits() RETURNS trigger LANGUAGE plpgsql AS
        $$ BEGIN PERFORM pg_advisory_xact_lock(TG_ARGV[0]::bigint); RETURN NULL; END $$;
    CREATE TRIGGER begun AFTER INSERT ON notenwart.ensemble_groups FOR EACH STATEMENT EXECUTE FUNCTION waits(1);
    CREATE TRIGGER shown AFTER DELETE ON notenwart.ensemble_groups FOR EACH STATEMENT EXECUTE FUNCTION waits(2);
    SELECT pg_advisory_lock(1)";

impl Held {
    async fn hold(band: &mut Band) -> Held {
        let mut held = band.place.database().await;
        held.execute(WAITS).await.unwrap();
        // For somebody new on an instrument nobody plays yet.
        band.member("nora", false, &[("Test tuba", Some(2))]).await;
        waits_at(band, 1).await;
        held.execute("SELECT pg_advisory_lock(2)").await.unwrap();
        Held(held)
    }

    /// Lets it go on until it has shown everything, and has `look` see what it showed before the next job runs.
    async fn go_on(mut self, band: &mut Band, look: impl AsyncFnOnce(&mut Band)) {
        self.0.execute("SELECT pg_advisory_unlock(1)").await.unwrap();
        waits_at(band, 2).await;
        look(band).await;
        self.0.execute("SELECT pg_advisory_unlock(2)").await.unwrap();
    }
}

async fn waits_at(band: &mut Band, place: i64) {
    let asked = "SELECT count(*) FROM pg_locks WHERE locktype = 'advisory' AND NOT granted AND objid::bigint = $1
                 AND database = (SELECT oid FROM pg_database WHERE datname = current_database())";
    let waits = async || sqlx::query_scalar::<_, i64>(asked).bind(place).fetch_one(&mut band.db).await.unwrap() == 1;
    until("the job waits", waits).await;
}

async fn document_of(band: &mut Band, label: &str) -> String {
    let asked = sqlx::query_scalar("SELECT document FROM notenwart.parts WHERE label = $1").bind(label);
    asked.fetch_one(&mut band.db).await.unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn what_is_deleted_while_the_job_runs_is_not_shown_again() {
    let Some(mut band) = Band::new().await else { return };
    band.is_in_step(&[LEA, HANA, HUGO, TINA]).await;
    let document = document_of(&mut band, "Tuba").await;
    let held = Held::hold(&mut band).await;
    // At once nobody but the staff sees it.
    let part = band.parts.remove("Tuba").unwrap();
    band.done("DELETE", &format!("/parts/{part}"), Value::Null).await;
    let look = async |band: &mut Band| {
        assert!(!band.is_shown("lea", &document).await && !band.is_shown("tina", &document).await);
        assert!(band.is_shown("ada", &document).await);
    };
    look(&mut band).await;
    held.go_on(&mut band, look).await;
    let labels = ["Horn 1", "Horn 2", "Horn", "Score"];
    band.is_in_step_with(&labels, &[("lea", &labels), HANA, HUGO]).await;
    band.end().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_that_moves_to_another_work_while_the_job_runs_is_shown_as_there() {
    let Some(mut band) = Band::new().await else { return };
    band.is_in_step(&[LEA, HANA, HUGO, TINA]).await;
    let document: String =
        sqlx::query_scalar("SELECT document FROM notenwart.sources").fetch_one(&mut band.db).await.unwrap();
    let held = Held::hold(&mut band).await;
    band.done("DELETE", &format!("/sources/{}", band.source), Value::Null).await;
    // The same file again, of a work no ensemble plays.
    let other = band.running.add("/works", &band.tokens["ada"], json!({"title": "Waltz"})).await;
    let (status, answer) = band.running.upload(&band.tokens["ada"], &other, "waltz.pdf", sample_pdf(5)).await;
    assert!(status.is_success(), "{answer}");
    let (again,): (String,) =
        sqlx::query_as("SELECT document FROM notenwart.sources").fetch_one(&mut band.db).await.unwrap();
    assert_eq!(again, document);
    let look = async |band: &mut Band| {
        assert!(!band.is_shown("lea", &document).await);
        assert!(band.is_shown("ada", &document).await);
    };
    held.go_on(&mut band, look).await;
    band.end().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_is_taken_back_while_the_job_runs_is_not_given() {
    let Some(mut band) = Band::new().await else { return };
    band.is_in_step(&[LEA, HANA, HUGO, TINA]).await;
    let (score, horn) = (document_of(&mut band, "Score").await, document_of(&mut band, "Horn 1").await);
    // Written past the program, so that the job that is held is the first to learn of them.
    let (ensemble, sam, otto) = (&band.ensemble, &band.ids["sam"], &band.ids["otto"]);
    let given = format!(
        "INSERT INTO notenwart.part_grants (ensemble, account, part) VALUES ('{ensemble}', '{sam}', '{}');
         INSERT INTO notenwart.ensemble_members (ensemble, account) VALUES ('{ensemble}', '{otto}');
         INSERT INTO notenwart.ensemble_member_plays (ensemble, account, instrument, number)
             VALUES ('{ensemble}', '{otto}', '{}', 1)",
        band.parts["Score"], band.instruments["Test horn"]
    );
    let to_sam = format!("/ensembles/{ensemble}/grants/{sam}/{}", band.parts["Score"]);
    band.place.database().await.execute(AssertSqlSafe(given)).await.unwrap();
    let held = Held::hold(&mut band).await;
    band.done("DELETE", &to_sam, Value::Null).await;
    band.done("DELETE", &format!("/ensembles/{}/members/{}", band.ensemble, band.ids["otto"]), Value::Null).await;
    let look = async |band: &mut Band| {
        assert!(!band.is_shown("sam", &score).await, "a single part");
        assert!(!band.is_shown("otto", &horn).await, "a seat");
    };
    held.go_on(&mut band, look).await;
    band.end().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn whoever_is_removed_while_the_job_runs_sees_nothing_more() {
    let Some(mut band) = Band::new().await else { return };
    band.is_in_step(&[LEA, HANA, HUGO, TINA]).await;
    let horn = document_of(&mut band, "Horn 1").await;
    let held = Held::hold(&mut band).await;
    band.done("DELETE", &format!("/people/{}", band.ids["hana"]), Value::Null).await;
    assert!(!band.is_shown("hana", &horn).await);
    held.go_on(&mut band, async |band: &mut Band| assert!(!band.is_shown("hana", &horn).await)).await;
    // And the next one is in step again.
    until("the part is shown to the others", async || band.is_shown("hugo", &horn).await).await;
    assert!(!band.is_shown("hana", &horn).await);
    band.end().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_bin_is_emptied_after_a_month() {
    let Some(mut band) = Band::new().await else { return };
    band.is_in_step(&[LEA, HANA, HUGO, TINA]).await;
    let documents: Vec<String> =
        sqlx::query_scalar("SELECT document FROM notenwart.parts WHERE label IN ('Tuba', 'Horn 2') ORDER BY label")
            .fetch_all(&mut band.db)
            .await
            .unwrap();
    for label in ["Horn 2", "Tuba"] {
        let part = band.parts.remove(label).unwrap();
        band.done("DELETE", &format!("/parts/{part}"), Value::Null).await;
    }
    // In the bin nobody but the staff sees them.
    let space = band.space.clone();
    let path = |document: &str| format!("/aktujo/api/v1/spaces/{space}/documents/{document}");
    let there = async |band: &Band, name: &str, document: &str| {
        band.running.send("GET", &path(document), &band.tokens[name], Value::Null).await.0 == StatusCode::OK
    };
    for document in &documents {
        assert!(there(&band, "ada", document).await);
        assert!(!there(&band, "lea", document).await && !there(&band, "tina", document).await);
    }
    // One for 31 days, the other for 29.
    let (mut db, mut other) = (band.place.database().await, band.place.database().await);
    let mut since = async |document: &str, days: i32| {
        sqlx::query(
            "UPDATE notenwart.binned SET since = now() - make_interval(days => $2) WHERE document = $1 AND is_there",
        )
        .bind(document)
        .bind(days)
        .execute(&mut db)
        .await
        .unwrap()
        .rows_affected()
    };
    assert_eq!((since(&documents[0], 31).await, since(&documents[1], 29).await), (1, 1));
    let queue = band.running.server.kernoid().unwrap().queue().clone();
    queue.add_now(NewJob::new("notenwart.empty_bin", Value::Null)).await.unwrap();
    until("the old one is deleted", async || !there(&band, "ada", &documents[0]).await).await;
    assert!(there(&band, "ada", &documents[1]).await);

    // Taken out again through aktujo, it is not deleted.
    let (status, answer) =
        band.running.send("POST", &format!("{}/restore", path(&documents[1])), &band.tokens["ada"], Value::Null).await;
    assert!(status.is_success(), "{status} {answer}");
    since(&documents[1], 31).await;
    queue.add_now(NewJob::new("notenwart.empty_bin", Value::Null)).await.unwrap();
    until("the bins are gone through", async || {
        let left: i64 =
            sqlx::query_scalar("SELECT count(*) FROM notenwart.binned").fetch_one(&mut other).await.unwrap();
        left == 0
    })
    .await;
    assert!(there(&band, "ada", &documents[1]).await);
    band.end().await;
}

/// Strokes on the first page, each in its colour.
fn strokes(colours: &[&str]) -> Value {
    let stroke = |colour| json!({"tool": "pen", "colour": colour, "width": 0.004, "points": [[0.1, 0.1], [0.4, 0.2]]});
    json!({"1": colours.iter().map(stroke).collect::<Vec<_>>()})
}

const RED: &str = "#ff0000";
const BLUE: &str = "#0000ff";

#[tokio::test(flavor = "multi_thread")]
async fn what_is_written_on_a_part_is_for_those_who_play_it() {
    let Some(mut band) = Band::new().await else { return };
    band.is_in_step(&[LEA, HANA, HUGO, TINA]).await;
    let horn = format!("/parts/{}/markings", band.parts["Horn 1"]);
    let shared = format!("{horn}/{}", band.ensemble);

    // For oneself, and nobody else sees it: not the leader and not the staff.
    let write = |pages: Value, since: Value| json!({"pages": pages, "since": since});
    let (status, mine) =
        band.running.api("PUT", &horn, &band.tokens["hana"], write(strokes(&[RED]), Value::Null)).await;
    assert_eq!(status, StatusCode::OK, "{mine}");
    for (name, layers) in [("hana", 2), ("hugo", 2), ("lea", 2), ("lib", 2)] {
        let (_, seen) = band.running.api("GET", &horn, &band.tokens[name], Value::Null).await;
        assert_eq!(seen.as_array().unwrap().len(), layers, "{name}");
        assert_eq!(seen[0]["pages"] == strokes(&[RED]), name == "hana", "{name}: {seen}");
        assert_eq!(seen[1]["edits"], ["lea", "lib"].contains(&name), "{name}: {seen}");
    }

    // For everyone who plays it: written by whoever leads, and the staff.
    let answer = band.running.api("PUT", &shared, &band.tokens["hana"], write(strokes(&[BLUE]), Value::Null)).await;
    refused(&answer, StatusCode::FORBIDDEN, "needs_leading");
    let (status, first) =
        band.running.api("PUT", &shared, &band.tokens["lea"], write(strokes(&[BLUE]), Value::Null)).await;
    assert_eq!(status, StatusCode::OK, "{first}");
    for name in ["hana", "hugo"] {
        let (_, seen) = band.running.api("GET", &horn, &band.tokens[name], Value::Null).await;
        assert_eq!(seen[1]["pages"], strokes(&[BLUE]), "{name}");
    }
    // Only on what is there: one of two devices looks again.
    let since = first["updated_at"].clone();
    for old in [Value::Null, json!("2026-01-01T00:00:00.000000Z")] {
        let answer = band.running.api("PUT", &shared, &band.tokens["lib"], write(strokes(&[]), old)).await;
        refused(&answer, StatusCode::CONFLICT, "changed");
    }
    let (status, _) = band.running.api("PUT", &shared, &band.tokens["lib"], write(strokes(&[BLUE, BLUE]), since)).await;
    assert_eq!(status, StatusCode::OK);
    let answer = band.running.api("PUT", &horn, &band.tokens["hugo"], write(strokes(&["red"]), Value::Null)).await;
    refused(&answer, StatusCode::UNPROCESSABLE_ENTITY, "markings");

    // On paper: one's own, the shared, or both.
    let printed = async |name: &str, query: &str| {
        let path = format!("/parts/{}/marked{query}", band.parts["Horn 1"]);
        let (status, _, bytes) = band.running.file(&path, &band.tokens[name]).await;
        assert_eq!(status, StatusCode::OK, "{name} {query}");
        let document = Document::load_mem(&bytes).unwrap();
        let content = document.get_page_content(document.get_pages()[&1]);
        let content = String::from_utf8_lossy(&content).into_owned();
        [content.matches("1.000 0.000 0.000 RG").count(), content.matches("0.000 0.000 1.000 RG").count()]
    };
    assert_eq!(printed("hana", "").await, [1, 2]);
    assert_eq!(printed("hana", "?own=false").await, [0, 2]);
    assert_eq!(printed("hana", "?shared=false").await, [1, 0]);
    assert_eq!(printed("hugo", "").await, [0, 2]);

    // Whoever does not see the part sees nothing on it and writes nothing.
    let marked = format!("/parts/{}/marked", band.parts["Horn 1"]);
    let nothing = async |band: &Band, name: &str| {
        for (method, path) in [("GET", &horn), ("GET", &marked), ("PUT", &horn), ("PUT", &shared)] {
            let body = if method == "PUT" { write(strokes(&[RED]), Value::Null) } else { Value::Null };
            let answer = band.running.api(method, path, &band.tokens[name], body).await;
            refused(&answer, StatusCode::NOT_FOUND, "unknown_part");
        }
    };
    for name in ["tina", "sam", "nora", "otto"] {
        nothing(&band, name).await;
    }
    // Neither does who plays it no more; what was theirs comes back with the part.
    band.member("hana", false, &[]).await;
    nothing(&band, "hana").await;
    band.member("hana", false, &[("Test horn", Some(1))]).await;
    let (_, seen) = band.running.api("GET", &horn, &band.tokens["hana"], Value::Null).await;
    assert_eq!(seen[0]["pages"], strokes(&[RED]));
    // Whoever leads no more does not write for others.
    band.member("lea", false, &[("Test horn", None)]).await;
    let answer = band.running.api("PUT", &shared, &band.tokens["lea"], write(strokes(&[]), Value::Null)).await;
    refused(&answer, StatusCode::FORBIDDEN, "needs_leading");
    // The shared of an ensemble that does not play the work any more are seen by nobody, the staff included.
    band.done("DELETE", &format!("/ensembles/{}/works/{}", band.ensemble, band.work), Value::Null).await;
    let (_, seen) = band.running.api("GET", &horn, &band.tokens["lib"], Value::Null).await;
    assert_eq!(seen.as_array().unwrap().len(), 1, "{seen}");
    // Out of the library, what someone wrote for themselves goes.
    band.done("DELETE", &format!("/people/{}", band.ids["hana"]), Value::Null).await;
    let left: i64 =
        sqlx::query_scalar("SELECT count(*) FROM notenwart.annotations").fetch_one(&mut band.db).await.unwrap();
    assert_eq!(left, 0);
    band.end().await;
}
