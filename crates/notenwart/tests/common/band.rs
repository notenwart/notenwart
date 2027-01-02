// SPDX-License-Identifier: AGPL-3.0-or-later
//! A library with people in every role and a work with a part for each case, for the tests of who sees what.

use std::collections::{BTreeMap, BTreeSet};

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgConnection};

use super::{Place, Running, sample_pdf};

/// A band and a choir with the same people's parts in them.
pub struct Band {
    pub place: Place,
    pub running: Running,
    pub db: PgConnection,
    pub space: String,
    /// By the name before the `@`.
    pub tokens: BTreeMap<&'static str, String>,
    pub ids: BTreeMap<&'static str, String>,
    pub instruments: BTreeMap<&'static str, String>,
    pub ensemble: String,
    pub work: String,
    pub source: String,
    /// By label.
    pub parts: BTreeMap<String, String>,
}

pub const PEOPLE: [(&str, &str); 8] = [
    ("lib", "library"),
    // Leads the band.
    ("lea", "leader"),
    // Is a leader, and leads nothing.
    ("otto", "leader"),
    // First horn.
    ("hana", "member"),
    // Every horn.
    ("hugo", "member"),
    ("tina", "member"),
    // In the band without an instrument.
    ("sam", "member"),
    // In no ensemble.
    ("nora", "member"),
];

pub const LABELS: [&str; 5] = ["Horn 1", "Horn 2", "Horn", "Tuba", "Score"];

impl Band {
    pub async fn new() -> Option<Band> {
        let place = Place::new().await?;
        let running = place.server().await;
        let ada = running.with_library().await;
        let (mut tokens, mut ids) = (BTreeMap::new(), BTreeMap::new());
        for (name, role) in PEOPLE {
            let address = format!("{name}@one.example");
            tokens.insert(name, running.person(&ada, &address, role).await);
            ids.insert(name, running.account(&address).await.to_string());
        }
        tokens.insert("ada", ada.clone());
        let family = running.add("/instrument-families", &ada, json!({"name": "Test"})).await;
        let mut instruments = BTreeMap::new();
        for name in ["Test horn", "Test tuba"] {
            let id = running.add("/instruments", &ada, json!({"name": name, "family_id": family})).await;
            instruments.insert(name, id);
        }
        let ensemble = running.add("/ensembles", &ada, json!({"name": "Band"})).await;
        let work = running.add("/works", &ada, json!({"title": "March"})).await;
        let (_, source) = running.upload(&ada, &work, "march.pdf", sample_pdf(5)).await;
        let source = source["id"].as_str().unwrap().to_owned();
        let mut db = place.database().await;
        let space = sqlx::query_scalar("SELECT space FROM notenwart.libraries").fetch_one(&mut db).await.unwrap();
        let mut band = Band {
            place,
            running,
            db,
            space,
            tokens,
            ids,
            instruments,
            ensemble,
            work,
            source,
            parts: BTreeMap::new(),
        };
        let (horn, tuba) = (band.instruments["Test horn"].clone(), band.instruments["Test tuba"].clone());
        for (page, (label, instrument, number)) in [
            ("Horn 1", Some(&horn), Some(1)),
            ("Horn 2", Some(&horn), Some(2)),
            ("Horn", Some(&horn), None),
            ("Tuba", Some(&tuba), None),
            ("Score", None, None),
        ]
        .into_iter()
        .enumerate()
        {
            let cut = json!({"source": band.source, "label": label, "instrument": instrument, "number": number,
                "pages": [page + 1]});
            let part = band.running.add(&format!("/works/{}/parts", band.work), &ada, cut).await;
            band.parts.insert(label.to_owned(), part);
        }
        band.member("lea", true, &[]).await;
        band.member("hana", false, &[("Test horn", Some(1))]).await;
        band.member("hugo", false, &[("Test horn", None)]).await;
        band.member("tina", false, &[("Test tuba", Some(1))]).await;
        band.member("sam", false, &[]).await;
        let works = json!({"works": [band.work]});
        band.done("POST", &format!("/ensembles/{}/works", band.ensemble), works).await;
        Some(band)
    }

    /// Has the administrator do something.
    pub async fn done(&self, method: &str, path: &str, body: Value) {
        let (status, answer) = self.running.api(method, path, &self.tokens["ada"], body).await;
        assert!(status.is_success(), "{method} {path}: {status} {answer}");
    }

    pub async fn member(&self, name: &str, leads: bool, plays: &[(&str, Option<i16>)]) {
        let plays: Vec<_> = plays
            .iter()
            .map(|(instrument, number)| json!({"instrument": self.instruments[instrument], "number": number}))
            .collect();
        let path = format!("/ensembles/{}/members/{}", self.ensemble, self.ids[name]);
        self.done("PUT", &path, json!({"leads": leads, "plays": plays})).await;
    }

    /// What notenwart told someone, the newest first.
    pub async fn notices(&self, name: &str) -> Vec<Value> {
        let path = "/v1/account/notifications";
        let (status, inbox) = self.running.send("GET", path, &self.tokens[name], Value::Null).await;
        assert_eq!(status, StatusCode::OK, "{inbox}");
        let notices = inbox["notices"].as_array().unwrap().iter();
        notices.filter(|notice| notice["program"] == "notenwart").cloned().collect()
    }

    pub async fn told(&self, name: &str) -> Vec<String> {
        self.notices(name).await.iter().map(|notice| notice["title"].as_str().unwrap().to_owned()).collect()
    }

    pub async fn is_in_step(&mut self, expected: &[(&'static str, &[&str])]) {
        self.is_in_step_with(&LABELS, expected).await;
    }

    /// As [`is_in_step`](Self::is_in_step), when the work has other parts.
    pub async fn is_in_step_with(&mut self, all: &[&str], expected: &[(&'static str, &[&str])]) {
        let mut wanted: BTreeMap<&str, BTreeSet<String>> = self.tokens.keys().map(|name| (*name, set(&[]))).collect();
        wanted.insert("ada", set(all));
        wanted.insert("lib", set(all));
        for (name, labels) in expected {
            wanted.insert(name, set(labels));
        }
        // notenwart itself goes by the tables: at once.
        for (name, labels) in &wanted {
            let token = &self.tokens[name];
            let music = self.music(token).await;
            let is_staff = ["ada", "lib"].contains(name);
            assert_eq!(music, if is_staff { set(&[]) } else { labels.clone() }, "the music of {name}");
            for (label, part) in &self.parts {
                let (status, _, _) = self.running.file(&format!("/parts/{part}/file"), token).await;
                // What is shown to them newly may take a moment.
                let is_shown = [StatusCode::OK, StatusCode::CONFLICT].contains(&status);
                assert_eq!(is_shown, labels.contains(label), "{name} and {label}: {status}");
                assert!(is_shown || status == StatusCode::NOT_FOUND || status == StatusCode::FORBIDDEN);
                // Of what they do not see they do not learn the name either.
                let (status, about) = self.running.api("GET", &format!("/parts/{part}"), token, Value::Null).await;
                assert_eq!(status == StatusCode::OK, labels.contains(label), "{name} and {label}: {about}");
                assert_eq!(about["label"].as_str(), labels.contains(label).then_some(label.as_str()));
            }
        }
        // The space follows.
        let rows: Vec<(String, String)> = sqlx::query_as(
            "SELECT document, label FROM notenwart.parts UNION ALL SELECT document, 'source' FROM notenwart.sources",
        )
        .fetch_all(&mut self.db)
        .await
        .unwrap();
        let named: BTreeMap<String, String> = rows.into_iter().collect();
        let mut last = String::new();
        let begun = std::time::Instant::now();
        while begun.elapsed().as_secs() < 60 {
            last.clear();
            for (name, labels) in &wanted {
                let mut labels = labels.clone();
                // Whoever sees a work in full sees its file.
                if labels.len() == all.len() {
                    labels.insert("source".into());
                }
                let mut shown = BTreeSet::new();
                for (document, label) in &named {
                    if self.is_shown(name, document).await {
                        shown.insert(label.clone());
                    }
                }
                if shown != labels {
                    last += &format!("aktujo shows {name} {shown:?}, not {labels:?}\n");
                }
            }
            if last.is_empty() {
                eprintln!("in step after {:?}", begun.elapsed());
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        assert!(last.is_empty(), "{last}");
        // And so every file is there.
        for (name, labels) in &wanted {
            for label in labels {
                let path = format!("/parts/{}/file", self.parts[label]);
                assert_eq!(self.running.file(&path, &self.tokens[name]).await.0, StatusCode::OK, "{name} and {label}");
            }
        }
    }

    /// The labels of the parts someone sees in their music.
    pub async fn music(&self, token: &str) -> BTreeSet<String> {
        let (status, music) = self.running.api("GET", "/music", token, Value::Null).await;
        if status != StatusCode::OK {
            return BTreeSet::new();
        }
        let works = music.as_array().unwrap().iter().flat_map(|ensemble| ensemble["works"].as_array().unwrap());
        works
            .flat_map(|work| work["parts"].as_array().unwrap())
            .map(|part| part["label"].as_str().unwrap().to_owned())
            .collect()
    }

    /// Whether aktujo's own interface shows someone a document, and gives them its file.
    pub async fn is_shown(&self, name: &str, document: &str) -> bool {
        let path = format!("/aktujo/api/v1/spaces/{}/documents/{document}", self.space);
        let (status, answer) = self.running.send("GET", &path, &self.tokens[name], Value::Null).await;
        let file =
            self.running.answer("GET", &format!("{path}/versions/1/file"), &self.tokens[name], Value::Null).await;
        assert_eq!(status, file.status(), "{name} {answer}");
        assert!([StatusCode::OK, StatusCode::NOT_FOUND, StatusCode::FORBIDDEN].contains(&status), "{status} {answer}");
        // That there is no such route would look the same.
        assert!(!answer.to_string().contains("unknown-path"), "{path}");
        status == StatusCode::OK
    }

    pub async fn groups(&mut self) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM notenwart.ensemble_groups").fetch_one(&mut self.db).await.unwrap()
    }

    pub async fn execute(&mut self, statement: &str) {
        sqlx::query(AssertSqlSafe(statement.to_owned())).execute(&mut self.db).await.unwrap();
    }

    pub async fn end(self) {
        self.running.server.stop().await.unwrap();
        drop(self.db);
        self.place.remove().await;
    }
}

pub fn set(labels: &[&str]) -> BTreeSet<String> {
    labels.iter().map(|label| (*label).to_owned()).collect()
}
