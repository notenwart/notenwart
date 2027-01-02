// SPDX-License-Identifier: AGPL-3.0-or-later
//! Whatever works on one device works the same on a server: every test here runs on SQLite, and on PostgreSQL if
//! `NOTENWART_TEST_POSTGRES` is the URL of one in which databases may be made.

use notenwart_core::{
    instruments::{Family, Instrument},
    loans, programmes,
    programmes::Entry,
    recordings::{self as core_recordings, Kind, Origin},
    works::Details,
};
use notenwart_store::{
    Db, ensembles, instruments,
    instruments::Written,
    is_gone, is_refused, is_taken, libraries, loans as lent, logos, markings,
    moving::{self, Kept, Rows},
    news, programmes as concerts, recordings, sharing, works,
    works::Cut,
};
use serde_json::json;
use sqlx::{AssertSqlSafe, Connection, PgConnection};
use uuid::Uuid;

/// Runs a test on a new SQLite file, then on a new database of the PostgreSQL there is.
async fn on_both(test: impl AsyncFn(&Db)) {
    let name = format!("notenwart_store_{}", Uuid::new_v4().simple());
    let folder = std::env::temp_dir().join(&name);
    std::fs::create_dir_all(&folder).unwrap();
    let db = Db::Sqlite(notenwart_store::sqlite::open(&folder.join("notenwart.db"), &[7; 32], || {}).await.unwrap());
    test(&db).await;
    db.close().await;
    std::fs::remove_dir_all(&folder).unwrap();

    let Ok(postgres) = std::env::var("NOTENWART_TEST_POSTGRES") else {
        eprintln!("NOTENWART_TEST_POSTGRES is not set: tested on SQLite alone");
        return;
    };
    let admin = async |statement: String| {
        let mut admin = PgConnection::connect(&postgres).await.unwrap();
        sqlx::query(AssertSqlSafe(statement)).execute(&mut admin).await.unwrap();
    };
    admin(format!("CREATE DATABASE {name}")).await;
    let url = format!("{}/{name}", postgres.rsplit_once('/').unwrap().0);
    let db = Db::from(notenwart_store::open(&serde_json::from_value(json!({ "url": url })).unwrap()).await.unwrap());
    test(&db).await;
    db.close().await;
    admin(format!("DROP DATABASE {name}")).await;
}

async fn library(db: &Db) -> Uuid {
    let id = Uuid::new_v4();
    let mut tx = db.begin().await.unwrap();
    libraries::insert(&mut tx, id, &format!("space {id}"), "staff", "de").await.unwrap();
    tx.commit().await.unwrap();
    id
}

fn work(title: &str) -> Details {
    Details { title: title.into(), ..Details::default() }
}

async fn added(db: &Db, library: Uuid, title: &str) -> Uuid {
    works::insert(db, library, &work(title)).await.unwrap()
}

/// A part of a new PDF of a work.
async fn part(db: &Db, work: Uuid, label: &str, instrument: Option<Uuid>, number: Option<i16>) -> Uuid {
    let (id, hash) = (Uuid::new_v4(), [Uuid::new_v4().into_bytes(), [0; 16]].concat());
    let source = works::insert_source(db, work, &format!("source of {id}"), "a.pdf", &hash, 9).await.unwrap();
    let cut = Cut { source, label: label.into(), instrument, number, pages: vec![3, 1, 2] };
    works::insert_part(db, id, work, &format!("document of {id}"), &cut).await.unwrap();
    id
}

async fn instrument(db: &Db, library: Uuid, family: Uuid, name: &str) -> Uuid {
    let new = Written { name: name.into(), family, transposition: None, aliases: vec![], sort: None };
    instruments::insert_one(db, library, &new).await.unwrap()
}

/// A moment as the API tells it, which clients compare as text.
fn is_moment(text: &str) -> bool {
    text.len() == 27 && text.ends_with('Z') && text.as_bytes()[19] == b'.' && text.as_bytes()[10] == b'T'
}

#[tokio::test]
async fn a_library() {
    on_both(async |db| {
        let id = library(db).await;
        let found = libraries::find(db, id).await.unwrap().unwrap();
        assert_eq!((found.staff.as_str(), found.language.as_str(), found.pictures), ("staff", "de", true));
        assert!(found.logo.is_none());
        libraries::show_pictures(db, id, false).await.unwrap();
        assert!(!libraries::find(db, id).await.unwrap().unwrap().pictures);
        assert!(libraries::find(db, Uuid::new_v4()).await.unwrap().is_none());
        for (step, done) in [("backups", true), ("notice", true), ("backups", true), ("notice", false)] {
            libraries::tick(db, id, step, done).await.unwrap();
        }
        let work = added(db, id, "Walzer").await;
        part(db, work, "Horn", None, None).await;
        let holds = libraries::holds(db, id).await.unwrap();
        assert_eq!((holds.works, holds.parts, holds.ensembles, holds.recordings), (1, 1, 0, 0));
        assert_eq!(holds.steps_done, ["backups"]);
        assert_eq!(libraries::organisations(db).await.unwrap(), [id]);

        // What is not done to the end did not happen.
        let mut tx = db.begin().await.unwrap();
        libraries::remove(&mut tx, id).await.unwrap();
        drop(tx);
        assert!(libraries::find(db, id).await.unwrap().is_some());
        libraries::remove(db, id).await.unwrap();
        assert!(works::documents(db, work).await.unwrap().is_empty());
    })
    .await;
}

#[tokio::test]
async fn works_are_found_in_any_case_of_any_letter() {
    on_both(async |db| {
        let id = library(db).await;
        let full = Details {
            title: "Über den Wolken".into(),
            composer: Some("Dvořák".into()),
            arranger: Some("100% Band".into()),
            lyricist: Some("Mey".into()),
            publisher: Some("Verlag".into()),
            instrumentation: Some("Chor".into()),
            difficulty: Some(3),
            duration_seconds: Some(200),
            source: Some("gekauft".into()),
            notes: Some("Notiz".into()),
            tags: vec!["Pop".into(), "Ähnlich \"so\"".into()],
            society_number: Some("42".into()),
            archive_location: Some("Schrank".into()),
        };
        let clouds = works::insert(db, id, &full).await.unwrap();
        let waltz = added(db, id, "an der Donau").await;
        added(db, id, "Zauberflöte").await;
        let found = works::find(db, id, clouds).await.unwrap().unwrap();
        assert_eq!(format!("{:?}", found.details), format!("{full:?}"));
        assert!(is_moment(&found.created_at) && found.created_at == found.updated_at, "{found:?}");
        assert!(works::find(db, Uuid::new_v4(), clouds).await.unwrap().is_none());

        let titles = async |text: Option<&str>, tag: Option<&str>, limit| -> Vec<String> {
            let listed = works::list(db, id, text, tag, limit, None).await.unwrap();
            listed.into_iter().map(|work| work.title).collect()
        };
        // "Ü" is after "Z" in both, as its code is.
        assert_eq!(titles(None, None, None).await, ["an der Donau", "Zauberflöte", "Über den Wolken"]);
        assert_eq!(titles(None, None, Some(2)).await, ["an der Donau", "Zauberflöte"]);
        for text in ["ÜBER", "dvořÁK", "0% b", "ähnlich", "WOLKEN", "42"] {
            assert_eq!(titles(Some(text), None, None).await, ["Über den Wolken"], "{text}");
        }
        // What LIKE takes for more than itself is meant as it is.
        for text in ["ü_er", "%z", "Notiz", "\\"] {
            assert!(titles(Some(text), None, None).await.is_empty(), "{text}");
        }
        assert_eq!(titles(Some("d"), None, Some(1)).await, ["an der Donau"]);
        assert_eq!(titles(None, Some("Pop"), None).await, ["Über den Wolken"]);
        assert!(titles(None, Some("pop"), None).await.is_empty());

        assert!(
            works::update(db, id, waltz, &Details { composer: Some("Dvořák".into()), ..work("Donau") }).await.unwrap()
        );
        assert!(!works::update(db, Uuid::new_v4(), waltz, &work("x")).await.unwrap());
        let used: Vec<_> = works::used(db, id).await.unwrap().into_iter().map(|u| (u.field, u.value)).collect();
        let used: Vec<_> = used.iter().map(|(field, value)| (field.as_str(), value.as_str())).collect();
        let expected = [
            ("arranger", "100% Band"),
            ("composer", "Dvořák"),
            ("instrumentation", "Chor"),
            ("publisher", "Verlag"),
            ("tag", "Pop"),
            ("tag", "Ähnlich \"so\""),
        ];
        assert_eq!(used, expected);
        assert!(works::remove(db, id, waltz).await.unwrap());
        assert!(!works::remove(db, id, waltz).await.unwrap());
    })
    .await;
}

#[tokio::test]
async fn files_and_parts() {
    on_both(async |db| {
        let id = library(db).await;
        let work = added(db, id, "Marsch").await;
        let source = works::insert_source(db, work, "d1", "b.pdf", &[1; 32], 9).await.unwrap();
        assert!(is_taken(&works::insert_source(db, work, "d2", "c.pdf", &[1; 32], 9).await.unwrap_err()));
        assert_eq!(works::uploaded_as(db, work, &[1; 32]).await.unwrap().as_deref(), Some("b.pdf"));
        let found = works::source(db, id, source).await.unwrap().unwrap();
        assert_eq!((found.sha256, found.pages, found.work), (vec![1; 32], 9, work));
        assert!(is_moment(&found.created_at));

        let families = [instruments::insert_family(db, id, "Blech", None).await.unwrap()];
        let horn = instrument(db, id, families[0], "Horn").await;
        let second = part(db, work, "Horn 2", Some(horn), Some(2)).await;
        let first = part(db, work, "Horn 1", Some(horn), Some(1)).await;
        let score = part(db, work, "Partitur", None, None).await;
        let parts = works::parts(db, work).await.unwrap();
        assert_eq!(parts.iter().map(|part| part.id).collect::<Vec<_>>(), [score, first, second]);
        assert_eq!((parts[1].pages.as_slice(), parts[1].number), ([3, 1, 2].as_slice(), Some(1)));

        let before = works::part(db, id, first).await.unwrap().unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        let cut = Cut { source, label: "Solo".into(), instrument: None, number: None, pages: vec![4] };
        assert!(works::update_part(db, first, &cut, false).await.unwrap());
        assert_eq!(works::part(db, id, first).await.unwrap().unwrap().updated_at, before.updated_at);
        assert!(works::update_part(db, first, &cut, true).await.unwrap());
        let after = works::part(db, id, first).await.unwrap().unwrap();
        assert!(is_moment(&after.updated_at) && after.updated_at > before.updated_at);
        assert_eq!((after.label.as_str(), after.pages.as_slice()), ("Solo", [4].as_slice()));
        assert_eq!(works::source_documents(db, source).await.unwrap().len(), 2);
        assert_eq!(works::documents(db, work).await.unwrap().len(), 7);
        works::remove_part(db, second).await.unwrap();
        // The parts made from it go with it.
        works::remove_source(db, source).await.unwrap();
        assert_eq!(works::parts(db, work).await.unwrap().len(), 1);
        assert_eq!(works::sources(db, work).await.unwrap().len(), 3);
    })
    .await;
}

#[tokio::test]
async fn instruments_in_their_order() {
    on_both(async |db| {
        let id = library(db).await;
        let mut tx = db.begin().await.unwrap();
        let clarinet = Instrument { name: "Klarinette", transposition: Some("B"), aliases: vec!["Clarinet", "Kl."] };
        let flute = Instrument { name: "Flöte", transposition: None, aliases: vec![] };
        let wood = Family { name: "Holz", instruments: vec![flute, clarinet] };
        instruments::insert(&mut tx, id, &[wood, Family { name: "Blech", instruments: vec![] }]).await.unwrap();
        tx.commit().await.unwrap();
        let listed = instruments::list(db, id).await.unwrap();
        assert_eq!(listed.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(), ["Flöte", "Klarinette"]);
        assert_eq!(
            (listed[1].aliases.as_slice(), listed[1].uses),
            (["Clarinet".to_owned(), "Kl.".into()].as_slice(), 0)
        );
        let families = instruments::families(db, id).await.unwrap();
        assert_eq!((families[0].name.as_str(), families[0].instruments, families[1].instruments), ("Holz", 2, 0));

        let (flute, clarinet) = (listed[0].id, listed[1].id);
        let again = Written {
            name: "FLÖTE".into(),
            family: families[1].id,
            transposition: None,
            aliases: vec!["Querflöte".into()],
            sort: None,
        };
        assert!(is_taken(&instruments::insert_one(db, id, &again).await.unwrap_err()));
        assert!(instruments::update(db, id, flute, &again).await.unwrap());
        let moved = instruments::list(db, id).await.unwrap();
        assert_eq!((moved[1].id, moved[1].sort, moved[1].aliases.len()), (flute, 10, 1));
        assert_eq!(instruments::count_of(db, id, &[flute, clarinet, Uuid::new_v4()]).await.unwrap(), 2);
        assert_eq!(instruments::count_of(db, id, &[]).await.unwrap(), 0);

        assert!(is_gone(&instruments::remove_family(db, id, families[0].id).await.unwrap_err()));
        let empty = instruments::insert_family(db, id, "Leer", None).await.unwrap();
        assert!(instruments::update_family(db, id, empty, "Leer", Some(5)).await.unwrap());
        assert!(instruments::remove_family(db, id, empty).await.unwrap());

        let work = added(db, id, "Marsch").await;
        part(db, work, "Flöte", Some(flute), None).await;
        assert!(!instruments::remove_unused(db, id, flute).await.unwrap());
        let band = ensembles::insert(db, id, "Band", None).await.unwrap();
        let me = Uuid::new_v4();
        let mut tx = db.begin().await.unwrap();
        ensembles::add_member(&mut tx, band, me).await.unwrap();
        for instrument in [flute, clarinet] {
            ensembles::add_plays(&mut tx, band, me, instrument, None).await.unwrap();
        }
        instruments::merge(&mut tx, flute, clarinet, &["Flöte".into()]).await.unwrap();
        tx.commit().await.unwrap();
        let left = instruments::list(db, id).await.unwrap();
        assert_eq!((left.len(), left[0].uses, left[0].aliases.as_slice()), (1, 2, ["Flöte".to_owned()].as_slice()));
    })
    .await;
}

#[tokio::test]
async fn ensembles_and_who_sees_what() {
    on_both(async |db| {
        let id = library(db).await;
        let (me, other) = (Uuid::new_v4(), Uuid::new_v4());
        let brass = instruments::insert_family(db, id, "Blech", None).await.unwrap();
        let (horn, tuba) = (instrument(db, id, brass, "Horn").await, instrument(db, id, brass, "Tuba").await);
        let band = ensembles::insert(db, id, "Band", Some("laut")).await.unwrap();
        assert!(is_taken(&ensembles::insert(db, id, "BAND", None).await.unwrap_err()));
        let (march, waltz) = (added(db, id, "Marsch").await, added(db, id, "Walzer").await);
        let first = part(db, march, "Horn 1", Some(horn), Some(1)).await;
        let second = part(db, march, "Horn 2", Some(horn), Some(2)).await;
        let bass = part(db, march, "Tuba", Some(tuba), None).await;
        part(db, waltz, "Horn 1", Some(horn), Some(1)).await;

        let mut tx = db.begin().await.unwrap();
        ensembles::put_member(&mut tx, band, me, false).await.unwrap();
        ensembles::add_plays(&mut tx, band, me, horn, Some(1)).await.unwrap();
        ensembles::add_plays(&mut tx, band, me, horn, Some(1)).await.unwrap();
        ensembles::put_member(&mut tx, band, other, true).await.unwrap();
        let (there, new) = ensembles::add_works(&mut tx, id, band, &[march, Uuid::new_v4()]).await.unwrap();
        assert_eq!((there, new), (1, vec![march]));
        assert_eq!(ensembles::add_works(&mut tx, id, band, &[march]).await.unwrap(), (1, vec![]));
        news::works_given(&mut tx, band, &[march], me).await.unwrap();
        tx.commit().await.unwrap();

        let listed = ensembles::list(db, id, me, None).await.unwrap();
        let [listed] = listed.as_slice() else { panic!("{listed:?}") };
        assert_eq!((listed.members, listed.works, listed.is_in, listed.leads), (2, 1, true, false));
        assert!(!ensembles::list(db, id, Uuid::new_v4(), Some(band)).await.unwrap()[0].is_in);
        let members = ensembles::members(db, band).await.unwrap();
        let mine = members.iter().find(|(member, _)| member.account == me).unwrap();
        assert_eq!((mine.1.len(), mine.1[0].instrument, mine.1[0].number), (1, horn, Some(1)));
        assert_eq!(ensembles::leads(db, band, other).await.unwrap(), Some(true));
        assert_eq!(ensembles::leads(db, band, Uuid::new_v4()).await.unwrap(), None);
        assert_eq!(ensembles::works(db, band).await.unwrap()[0].title, "Marsch");
        assert_eq!(ensembles::memberships(db, id).await.unwrap().len(), 2);

        let sees = async |account, leads| -> Vec<Uuid> {
            let seen = sharing::visible(db, id, account, leads).await.unwrap();
            assert!(seen.iter().all(|part| part.pages == 3 && is_moment(&part.updated_at) && part.marked_at.is_none()));
            seen.into_iter().map(|part| part.part).collect()
        };
        assert_eq!(sees(me, true).await, [first]);
        assert_eq!(sees(other, true).await, [first, second, bass]);
        assert!(sees(other, false).await.is_empty());
        assert!(sharing::sees_part(db, me, false, first).await.unwrap());
        assert!(!sharing::sees_part(db, me, false, second).await.unwrap());
        assert!(sharing::sees_work(db, me, false, march).await.unwrap());
        assert!(!sharing::sees_work(db, me, false, waltz).await.unwrap());
        assert_eq!(sharing::led_works(db, other, &[march, waltz]).await.unwrap(), [march]);
        assert_eq!(works::list(db, id, None, None, None, Some(other)).await.unwrap().len(), 1);
        assert!(works::list(db, id, Some("marsch"), None, None, Some(me)).await.unwrap().is_empty());

        ensembles::stop_leading(db, id, other).await.unwrap();
        assert_eq!(ensembles::leads(db, band, other).await.unwrap(), Some(false));
        ensembles::set_look(db, band, Some("🎺"), Some("#1d2B45")).await.unwrap();
        assert!(ensembles::set_look(db, band, None, Some("red")).await.is_err());
        ensembles::update(db, band, "Bläser", None).await.unwrap();
        let mut tx = db.begin().await.unwrap();
        assert!(ensembles::remove_work(&mut tx, band, march).await.unwrap());
        assert!(!ensembles::remove_work(&mut tx, band, march).await.unwrap());
        tx.commit().await.unwrap();
        ensembles::remove_member(db, band, me).await.unwrap();
        assert_eq!(ensembles::leave_all(db, id, other).await.unwrap(), 1);
        assert!(ensembles::members(db, band).await.unwrap().is_empty());
        ensembles::remove(db, band).await.unwrap();
        assert!(ensembles::list(db, id, me, None).await.unwrap().is_empty());
    })
    .await;
}

#[tokio::test]
async fn programmes_in_their_order() {
    on_both(async |db| {
        let id = library(db).await;
        let band = ensembles::insert(db, id, "Band", None).await.unwrap();
        let march = added(db, id, "Marsch").await;
        let mut tx = db.begin().await.unwrap();
        ensembles::add_works(&mut tx, id, band, &[march]).await.unwrap();
        tx.commit().await.unwrap();
        let some_day = programmes::Details { name: "Irgendwann".into(), ..programmes::Details::default() };
        let spring = programmes::Details {
            name: "Frühling".into(),
            date: Some("2027-04-25".into()),
            start_time: Some("19:30".into()),
            venue: Some("Halle".into()),
            notes: None,
        };
        concerts::insert(db, band, &some_day).await.unwrap();
        let concert = concerts::insert(db, band, &spring).await.unwrap();
        let listed = concerts::list(db, &[band]).await.unwrap();
        assert_eq!(listed.iter().map(|p| p.details.clone()).collect::<Vec<_>>(), [spring.clone(), some_day]);
        assert!(concerts::list(db, &[]).await.unwrap().is_empty());
        assert_eq!(concerts::ensemble(db, id, concert).await.unwrap(), Some(band));

        let pause = Entry::Break { label: "Pause".into(), duration_seconds: Some(900), note: None };
        let piece = Entry::Work { work: march, note: Some("leise".into()) };
        for entries in [vec![piece.clone(), pause.clone()], vec![pause, piece]] {
            let mut tx = db.begin().await.unwrap();
            assert!(concerts::set_items(&mut tx, concert, &entries).await.unwrap());
            assert!(!concerts::set_items(&mut tx, Uuid::new_v4(), &entries).await.unwrap());
            news::programme_changed(&mut tx, band, concert, Uuid::new_v4()).await.unwrap();
            tx.commit().await.unwrap();
        }
        let items = concerts::items(db, &[concert]).await.unwrap();
        assert_eq!((items[0].label.as_deref(), items[0].duration_seconds), (Some("Pause"), Some(900)));
        assert_eq!((items[1].title.as_deref(), items[1].note.as_deref()), (Some("Marsch"), Some("leise")));
        concerts::update(db, concert, &programmes::Details { date: None, ..spring }).await.unwrap();
        // A work the ensemble no longer plays leaves its programmes.
        let mut tx = db.begin().await.unwrap();
        ensembles::remove_work(&mut tx, band, march).await.unwrap();
        tx.commit().await.unwrap();
        assert_eq!(concerts::items(db, &[concert]).await.unwrap().len(), 1);
        concerts::remove(db, concert).await.unwrap();
        assert_eq!(concerts::list(db, &[band]).await.unwrap().len(), 1);
    })
    .await;
}

#[tokio::test]
async fn markings_are_not_overwritten() {
    on_both(async |db| {
        let id = library(db).await;
        let (me, other) = (Uuid::new_v4(), Uuid::new_v4());
        let band = ensembles::insert(db, id, "Band", None).await.unwrap();
        let march = added(db, id, "Marsch").await;
        let score = part(db, march, "Partitur", None, None).await;
        let mut tx = db.begin().await.unwrap();
        ensembles::put_member(&mut tx, band, me, true).await.unwrap();
        ensembles::add_works(&mut tx, id, band, &[march]).await.unwrap();
        tx.commit().await.unwrap();

        assert!(markings::own(db, me, score).await.unwrap().is_none());
        let pages = json!({ "1": [{ "points": [0.5, 1], "text": "ü\"" }] });
        let mut since = markings::write_own(db, me, score, &pages, None).await.unwrap().unwrap();
        assert!(is_moment(&since));
        assert!(markings::write_own(db, me, score, &json!({}), None).await.unwrap().is_none());
        assert!(
            markings::write_own(db, me, score, &json!({}), Some("2027-01-01T00:00:00.000000Z"))
                .await
                .unwrap()
                .is_none()
        );
        // However fast: each is later than the one before.
        for _ in 0..20 {
            let next = markings::write_own(db, me, score, &pages, Some(&since)).await.unwrap().unwrap();
            assert!(is_moment(&next) && next > since, "{since} {next}");
            since = next;
        }
        let own = markings::own(db, me, score).await.unwrap().unwrap();
        assert_eq!((own.pages, own.updated_at), (pages.clone(), since.clone()));

        let mut tx = db.begin().await.unwrap();
        let shared = markings::write_shared(&mut tx, band, score, me, &pages, None).await.unwrap().unwrap();
        news::marked(&mut tx, band, score, me).await.unwrap();
        tx.commit().await.unwrap();
        assert!(markings::write_shared(db, band, score, me, &pages, None).await.unwrap().is_none());
        let next = markings::write_shared(db, band, score, me, &pages, Some(&shared)).await.unwrap().unwrap();
        assert!(next > shared);
        let seen = markings::shared(db, me, false, true, score).await.unwrap();
        assert_eq!((seen.len(), seen[0].edits, &seen[0].marked.as_ref().unwrap().pages), (1, true, &pages));
        assert!(markings::shared(db, other, false, true, score).await.unwrap().is_empty());
        assert!(markings::shared(db, other, true, false, score).await.unwrap()[0].edits);
        let visible = sharing::visible(db, id, me, true).await.unwrap();
        assert_eq!(visible[0].marked_at.as_ref(), Some(since.as_str().max(&next).to_owned()).as_ref());
        markings::forget(db, id, me).await.unwrap();
        assert!(markings::own(db, me, score).await.unwrap().is_none());
        assert_eq!(sharing::visible(db, id, me, true).await.unwrap()[0].marked_at, Some(next));
    })
    .await;
}

#[tokio::test]
async fn recordings_of_a_work() {
    on_both(async |db| {
        let id = library(db).await;
        let march = added(db, id, "Marsch").await;
        let score = part(db, march, "Partitur", None, None).await;
        let details = |title: &str, kind| core_recordings::Details {
            title: title.into(),
            kind,
            origin: Origin::Recorded,
            part: (kind == Kind::Practice).then_some(score),
            instrument: None,
            number: None,
            duration_seconds: Some(61.5),
        };
        let new = |document: &'static str, hash: &'static [u8]| recordings::New {
            work: march,
            document,
            media_type: "audio/mpeg",
            sha256: hash,
            by: Uuid::new_v4(),
        };
        let practice = recordings::insert(db, new("r1", &[1; 32]), &details("Üben", Kind::Practice)).await.unwrap();
        recordings::insert(db, new("r2", &[2; 32]), &details("Konzert", Kind::Full)).await.unwrap();
        let listed = recordings::list(db, march).await.unwrap();
        assert_eq!(listed.iter().map(|r| r.details.title.as_str()).collect::<Vec<_>>(), ["Konzert", "Üben"]);
        assert_eq!((listed[1].details.part, listed[1].details.duration_seconds), (Some(score), Some(61.5)));
        assert_eq!(recordings::known_as(db, march, &[1; 32]).await.unwrap().as_deref(), Some("Üben"));
        let changed = core_recordings::Details { duration_seconds: None, ..details("Neu", Kind::Practice) };
        assert!(recordings::update(db, practice, &changed).await.unwrap());
        let found = recordings::find(db, id, practice).await.unwrap().unwrap();
        assert_eq!((found.details.title.as_str(), found.details.duration_seconds), ("Neu", Some(61.5)));
        recordings::remove(db, practice).await.unwrap();
        assert!(recordings::find(db, id, practice).await.unwrap().is_none());
    })
    .await;
}

#[tokio::test]
async fn logos_by_their_version() {
    on_both(async |db| {
        let id = library(db).await;
        let band = ensembles::insert(db, id, "Band", None).await.unwrap();
        for (ensemble, second) in [(None, b"two"), (Some(band), b"six")] {
            assert!(logos::find(db, id, ensemble).await.unwrap().is_none());
            logos::put(db, id, ensemble, "image/png", b"one").await.unwrap();
            let one = logos::find(db, id, ensemble).await.unwrap().unwrap();
            logos::put(db, id, ensemble, "image/jpeg", second).await.unwrap();
            let two = logos::find(db, id, ensemble).await.unwrap().unwrap();
            assert_eq!((two.media_type.as_str(), two.bytes.as_slice()), ("image/jpeg", second.as_slice()));
            assert!(one.version != two.version && two.version.len() == 16);
        }
        let shown = libraries::find(db, id).await.unwrap().unwrap().logo;
        assert!(shown.is_some() && shown != ensembles::list(db, id, band, None).await.unwrap()[0].logo);
        logos::remove(db, id, None).await.unwrap();
        assert!(logos::find(db, id, None).await.unwrap().is_none());
        assert!(logos::find(db, id, Some(band)).await.unwrap().is_some());
    })
    .await;
}

#[tokio::test]
async fn loans_until_they_come_back() {
    on_both(async |db| {
        let id = library(db).await;
        let march = added(db, id, "Marsch").await;
        let details = loans::Details {
            item: "Horn 1".into(),
            quantity: 2,
            borrower: None,
            borrower_name: Some("Kim".into()),
            lent_on: Some("2027-01-31".into()),
            due_on: Some("2027-02-28".into()),
            returned_on: None,
            note: Some("vorsichtig".into()),
        };
        let loan = lent::insert(db, id, march, &details, "Kim").await.unwrap();
        let today =
            lent::insert(db, id, march, &loans::Details { lent_on: None, ..details.clone() }, "Kim").await.unwrap();
        assert!(lent::is_lent(db, march).await.unwrap());
        let all = lent::Which { returned: true, ..lent::Which::default() };
        let found = lent::list(db, id, lent::Which { id: Some(loan), ..all }).await.unwrap();
        assert_eq!((found[0].lent_on.as_str(), found[0].due_on.as_deref()), ("2027-01-31", Some("2027-02-28")));
        assert_eq!((found[0].quantity, found[0].title.as_str()), (2, "Marsch"));
        let one = lent::list(db, id, lent::Which { id: Some(today), ..all }).await.unwrap();
        assert!(programmes::is_date(&one[0].lent_on), "{}", one[0].lent_on);
        let back = loans::Details { returned_on: Some("2027-02-01".into()), lent_on: None, ..details };
        assert!(lent::update(db, loan, &back, "Kim").await.unwrap());
        assert_eq!(lent::list(db, id, lent::Which::default()).await.unwrap().len(), 1);
        let returned = lent::list(db, id, lent::Which { work: Some(march), ..all }).await.unwrap();
        // Those that are back come last, and when it was lent stays.
        assert_eq!((returned[1].id, returned[1].lent_on.as_str()), (loan, "2027-01-31"));
        lent::remove(db, today).await.unwrap();
        assert!(!lent::is_lent(db, march).await.unwrap());
    })
    .await;
}

#[tokio::test]
async fn documents_nothing_names_go_into_the_bin() {
    on_both(async |db| {
        let id = library(db).await;
        let march = added(db, id, "Marsch").await;
        works::insert_source(db, march, "used", "a.pdf", &[1; 32], 1).await.unwrap();
        let documents = ["used".to_owned(), "free".into(), "free".into(), "other".into()];
        let mut binned = sharing::bin(db, id, &documents).await.unwrap();
        binned.sort();
        assert_eq!(binned, ["free", "other"]);
        assert_eq!(sharing::to_be_binned(db, id).await.unwrap().len(), 2);
        assert!(sharing::long_binned(db, id, 0).await.unwrap().is_empty());
        sharing::are_binned(db, &["free".into()]).await.unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        assert_eq!(sharing::long_binned(db, id, 0).await.unwrap(), ["free"]);
        assert_eq!(sharing::to_be_binned(db, id).await.unwrap(), ["other"]);
        assert!(sharing::long_binned(db, id, 1).await.unwrap().is_empty());
        sharing::bin(db, id, &["free".into()]).await.unwrap();
        assert!(sharing::long_binned(db, id, 0).await.unwrap().is_empty());
        sharing::unbin(db, &documents).await.unwrap();
    })
    .await;
}

/// Everything there can be in a library goes through a file into another one and is the same there.
#[tokio::test]
async fn a_library_moves() {
    on_both(async |db| {
        let (here, person) = (library(db).await, Uuid::new_v4());
        let winds = instruments::insert_family(db, here, "Winds", None).await.unwrap();
        let horn = instrument(db, here, winds, "Horn").await;
        let march = added(db, here, "März").await;
        let first = part(db, march, "Horn 1", Some(horn), Some(1)).await;
        let sound = core_recordings::Details {
            title: "Slow".into(),
            kind: Kind::Practice,
            origin: Origin::Recorded,
            part: Some(first),
            instrument: None,
            number: None,
            duration_seconds: Some(1.5),
        };
        let new =
            recordings::New { work: march, document: "a sound", media_type: "audio/wav", sha256: &[3; 32], by: person };
        recordings::insert(db, new, &sound).await.unwrap();
        let band = ensembles::insert(db, here, "Band", Some("Loud")).await.unwrap();
        ensembles::set_look(db, band, Some("🎺"), Some("#1d2b45")).await.unwrap();
        let mut tx = db.begin().await.unwrap();
        ensembles::put_member(&mut tx, band, person, true).await.unwrap();
        ensembles::add_plays(&mut tx, band, person, horn, None).await.unwrap();
        ensembles::add_works(&mut tx, here, band, &[march]).await.unwrap();
        tx.commit().await.unwrap();
        let concert = programmes::Details {
            name: "Spring".into(),
            date: Some("2027-04-25".into()),
            start_time: Some("19:30".into()),
            ..Default::default()
        };
        let concert = concerts::insert(db, band, &concert).await.unwrap();
        let pause = Entry::Break { label: "Interval".into(), duration_seconds: Some(900), note: None };
        let mut tx = db.begin().await.unwrap();
        concerts::set_items(&mut tx, concert, &[Entry::Work { work: march, note: None }, pause]).await.unwrap();
        tx.commit().await.unwrap();
        let pages = json!({ "1": [{ "tool": "pen" }] });
        markings::write_own(db, person, first, &pages, None).await.unwrap();
        markings::write_shared(db, band, first, person, &pages, None).await.unwrap();
        for borrower in [Some(person), None] {
            let loan = loans::Details { item: "Score".into(), quantity: 2, borrower, ..Default::default() };
            lent::insert(db, here, march, &loan, "Ada").await.unwrap();
        }

        let mut tx = db.begin().await.unwrap();
        let before = moving::read(&mut tx, here, person).await.unwrap();
        drop(tx);
        let written = serde_json::to_value(&before).unwrap();
        for (table, rows) in written.as_object().unwrap() {
            assert!(!rows.as_array().unwrap().is_empty(), "nothing in {table}");
        }

        // In the file, the bytes stand for the documents.
        let mut rows: Rows = serde_json::from_value(written.clone()).unwrap();
        let mut files = std::collections::HashMap::new();
        let named =
            rows.sources.iter_mut().map(|one| &mut one.file).chain(rows.parts.iter_mut().map(|one| &mut one.file));
        for file in named.chain(rows.recordings.iter_mut().map(|one| &mut one.file)) {
            let sha256 = format!("{:064x}", files.len() + 1);
            let document = std::mem::replace(file, sha256.clone());
            files.insert(sha256, Kept { document, media_type: "audio/wav".into() });
        }
        assert!(rows.is_whole());
        let (there, somebody) = (library(db).await, Uuid::new_v4());
        let write = async |rows: &Rows| {
            let mut tx = db.begin().await.unwrap();
            moving::write(&mut tx, there, somebody, rows, &files).await?;
            tx.commit().await
        };
        // Both cannot be here at once.
        assert!(is_taken(&write(&rows).await.unwrap_err()));
        libraries::remove(db, here).await.unwrap();
        let mut wrong = rows.clone();
        wrong.works[0].title = String::new();
        assert!(is_refused(&write(&wrong).await.unwrap_err()));
        assert_eq!(libraries::holds(db, there).await.unwrap().works, 0);
        write(&rows).await.unwrap();
        let mut tx = db.begin().await.unwrap();
        let after = moving::read(&mut tx, there, somebody).await.unwrap();
        drop(tx);
        assert_eq!(serde_json::to_value(&after).unwrap(), written);

        // What names something that is not in the file could name somebody else's.
        type Change = fn(&mut Rows);
        let changes: [Change; 9] = [
            |rows| rows.instruments[0].family = Uuid::new_v4(),
            |rows| rows.sources[0].work = Uuid::new_v4(),
            |rows| rows.parts[0].source = Uuid::new_v4(),
            |rows| rows.recordings[0].part = Some(Uuid::new_v4()),
            |rows| rows.given[0].work = Uuid::new_v4(),
            |rows| rows.items[0].programme = Uuid::new_v4(),
            |rows| rows.markings[0].part = Uuid::new_v4(),
            |rows| rows.loans[0].work = Uuid::new_v4(),
            |rows| rows.works.push(rows.works[0].clone()),
        ];
        for (at, change) in changes.into_iter().enumerate() {
            let mut wrong = rows.clone();
            change(&mut wrong);
            assert!(!wrong.is_whole(), "{at}");
        }
    })
    .await;
}
