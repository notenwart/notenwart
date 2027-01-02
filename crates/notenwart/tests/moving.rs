// SPDX-License-Identifier: AGPL-3.0-or-later
//! A library moves as a file: from one device to another, and to a server.

mod common;

use std::collections::BTreeMap;

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use common::{API, Alone, Client, Place, page_widths, refused, sample_pdf, silence};
use kernoid_codec::zip::read::entries;
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

async fn ok(client: &Client, method: &str, path: &str, token: &str, body: Value) -> Value {
    let (status, answer) = client.api(method, path, token, body).await;
    assert!(status.is_success(), "{method} {path}: {status} {answer}");
    answer
}

/// A library with something of everything, as its file.
async fn exported() -> BTreeMap<String, Vec<u8>> {
    let alone = Alone::new().await;
    let (client, token) = (&alone.client, &alone.token);
    let work = client.add("/works", token, json!({ "title": "März", "tags": ["Polka"] })).await;
    let other = client.add("/works", token, json!({ "title": "Other" })).await;
    let (_, source) = client.upload(token, &work, "All.pdf", sample_pdf(3)).await;
    client.upload(token, &other, "Same.pdf", sample_pdf(3)).await;
    let horn = ok(client, "GET", "/instruments", token, Value::Null).await[0]["id"].clone();
    let cut = json!({ "source": source["id"], "label": "Horn", "instrument": horn, "pages": [2] });
    let part = client.add(&format!("/works/{work}/parts"), token, cut).await;
    let uri = format!("{API}/works/{work}/recordings?name=a.wav&title=Concert&origin=recorded&kind=full");
    let request = Request::builder().method("POST").uri(uri).header("host", &client.host);
    let request = request.header("authorization", format!("Bearer {token}")).body(Body::from(silence(128))).unwrap();
    assert_eq!(client.app.clone().oneshot(request).await.unwrap().status(), StatusCode::CREATED);
    let band = client.add("/ensembles", token, json!({ "name": "Band" })).await;
    ok(client, "POST", &format!("/ensembles/{band}/works"), token, json!({ "works": [work] })).await;
    let logo = b"\x89PNG\r\n\x1a\nlogo";
    let at = format!("{API}/ensembles/{band}/logo");
    assert!(client.put_bytes(&at, token, logo).await.is_success());
    let concert = json!({ "name": "Spring", "date": "2027-04-25", "start_time": "19:30" });
    let concert = client.add(&format!("/ensembles/{band}/programmes"), token, concert).await;
    let items = json!({ "items": [{ "kind": "work", "work": work }, { "kind": "break", "label": "Interval" }] });
    ok(client, "PUT", &format!("/programmes/{concert}/items"), token, items).await;
    let stroke = json!({ "tool": "pen", "colour": "#1d2b45", "width": 0.004, "points": [[0.1, 0.1], [0.2, 0.2]] });
    for path in [format!("/parts/{part}/markings"), format!("/parts/{part}/markings/{band}")] {
        ok(client, "PUT", &path, token, json!({ "pages": { "1": [stroke] }, "since": null })).await;
    }
    client.add(&format!("/works/{work}/loans"), token, json!({ "item": "Score", "borrower_name": "Karl" })).await;
    let files = taken_out(client, token).await;
    alone.end().await;
    files
}

/// What is in the file, by its path.
async fn taken_out(client: &Client, token: &str) -> BTreeMap<String, Vec<u8>> {
    let (status, headers, zip) = client.file("/local/export", token).await;
    assert_eq!(status, StatusCode::OK);
    let named = headers["content-disposition"].to_str().unwrap();
    assert_eq!(named, "attachment; filename*=UTF-8''Mine.notenwart");
    // Safari would name it after its type.
    assert_eq!(headers["content-type"], "application/octet-stream");
    entries(&zip).unwrap().into_iter().map(|entry| (entry.name, entry.content)).collect()
}

fn rows(files: &BTreeMap<String, Vec<u8>>) -> Value {
    serde_json::from_slice(&files["notenwart.json"]).unwrap()
}

/// Reads a library in as the web app does, and looks at what came of it.
async fn goes_in(client: &Client, token: &str, files: &BTreeMap<String, Vec<u8>>) {
    let rows = rows(files);
    let (trial, real) = ("/library/import?trial=true", "/library/import");
    let (_, would) = client.api("POST", trial, token, rows.clone()).await;
    let counted = json!({ "done": false, "works": 2, "parts": 1, "recordings": 1, "ensembles": 1, "programmes": 1,
        "loans": 1, "missing": would["missing"] });
    assert_eq!(would, counted);
    // The same file for two works comes once.
    assert_eq!(would["missing"].as_array().unwrap().len(), 3);
    refused(&client.api("POST", real, token, rows.clone()).await, StatusCode::CONFLICT, "files_missing");

    let named = rows["files"].as_array().unwrap();
    for file in named {
        let (sha256, name) = (file["sha256"].as_str().unwrap(), file["name"].as_str().unwrap().replace(' ', "%20"));
        let name = if name.is_ascii() { name } else { "part.pdf".into() };
        let at = format!("{API}/library/files/{sha256}?name={name}&part={}", file["part"]);
        let bytes = &files[file["path"].as_str().unwrap()];
        let damaged = client.put_bytes(&at, token, &bytes[1..]).await;
        assert_eq!(damaged, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(client.put_bytes(&at, token, bytes).await, StatusCode::NO_CONTENT);
    }
    // What a file is was seen when it came: a sound is no PDF, whatever the rows say.
    let mut wrong = rows.clone();
    wrong["sources"][0]["file"] = rows["recordings"][0]["file"].clone();
    refused(&client.api("POST", real, token, wrong).await, StatusCode::UNPROCESSABLE_ENTITY, "no_library");
    for (table, field, value) in [
        ("works", "created_at", json!("yesterday")),
        ("works", "title", json!("")),
        ("parts", "pages", json!([9])),
        ("parts", "work", json!(Uuid::new_v4())),
        ("programmes", "date", json!("2027-02-30")),
        ("loans", "lent_on", json!("never")),
        ("ensembles", "colour", json!("red")),
        ("markings", "pages", json!({ "1": [{ "tool": "pen", "colour": "x", "width": 1, "points": [] }] })),
        ("logos", "bytes", json!("PHN2Zz4=")),
    ] {
        let mut wrong = rows.clone();
        wrong[table][0][field] = value;
        let (status, answer) = client.api("POST", real, token, wrong).await;
        assert_eq!(
            (status, &answer["code"]),
            (StatusCode::UNPROCESSABLE_ENTITY, &json!("no_library")),
            "{table}.{field}"
        );
    }
    let mut newer = rows.clone();
    newer["format"] = json!(2);
    refused(&client.api("POST", real, token, newer).await, StatusCode::UNPROCESSABLE_ENTITY, "other_format");
    assert_eq!(ok(client, "GET", "/works", token, Value::Null).await, json!([]));

    let did = ok(client, "POST", real, token, rows.clone()).await;
    assert_eq!((&did["done"], &did["missing"]), (&json!(true), &json!([])));
    refused(&client.api("POST", real, token, rows.clone()).await, StatusCode::CONFLICT, "not_empty");

    let work = rows["works"][0]["id"].as_str().unwrap();
    let whole = ok(client, "GET", &format!("/works/{work}"), token, Value::Null).await;
    assert_eq!((&whole["work"]["title"], &whole["work"]["tags"]), (&json!("März"), &json!(["Polka"])));
    let part = rows["parts"][0]["id"].as_str().unwrap();
    assert_eq!((&whole["parts"][0]["id"], &whole["parts"][0]["label"]), (&json!(part), &json!("Horn")));
    assert_eq!(page_widths(&client.file(&format!("/parts/{part}/file"), token).await.2), [200]);
    let source = whole["sources"][0]["id"].as_str().unwrap();
    assert_eq!(client.file(&format!("/sources/{source}/file"), token).await.2, sample_pdf(3));
    let recording = rows["recordings"][0]["id"].as_str().unwrap();
    assert_eq!(client.file(&format!("/recordings/{recording}/file"), token).await.2, silence(128));
    let music = ok(client, "GET", "/music", token, Value::Null).await;
    assert_eq!(music[0]["programmes"][0]["items"].as_array().unwrap().len(), 2);
    let written = ok(client, "GET", &format!("/parts/{part}/markings"), token, Value::Null).await;
    assert!(
        written.as_array().unwrap().iter().all(|layer| layer["pages"]["1"][0]["tool"] == json!("pen")),
        "{written}"
    );
    assert_eq!(ok(client, "GET", "/loans", token, Value::Null).await[0]["borrower_name"], json!("Karl"));
    let band = rows["ensembles"][0]["id"].as_str().unwrap();
    assert_eq!(client.file(&format!("/ensembles/{band}/logo"), token).await.2, b"\x89PNG\r\n\x1a\nlogo");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_library_moves_to_another_device() {
    let files = exported().await;
    let alone = Alone::new().await;
    goes_in(&alone.client, &alone.token, &files).await;
    // And out again as it was.
    let again = taken_out(&alone.client, &alone.token).await;
    let of = |files: &BTreeMap<String, Vec<u8>>| {
        let mut rows = rows(files);
        // The name a file had first is the one it keeps.
        rows.as_object_mut().unwrap().remove("files");
        rows
    };
    assert_eq!(of(&again), of(&files));
    assert_eq!(again.keys().collect::<Vec<_>>(), files.keys().collect::<Vec<_>>());
    alone.end().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_library_moves_to_a_server() {
    let Some(place) = Place::new().await else { return };
    let running = place.server().await;
    let ada = running.with_library().await;
    let files = exported().await;
    let lib = running.person(&ada, "lib@one.example", "library").await;
    let answer = running.api("POST", "/library/import?trial=true", &lib, rows(&files)).await;
    refused(&answer, StatusCode::FORBIDDEN, "needs_admin");
    assert_eq!(running.put_bytes(&format!("{API}/library/files/ab?name=a"), &lib, b"a").await, StatusCode::FORBIDDEN);
    // A library with other people in it is not taken out.
    assert_eq!(running.api("GET", "/local/export", &ada, Value::Null).await.0, StatusCode::NOT_FOUND);
    goes_in(&running, &ada, &files).await;
    // Nothing of it is on its way into the bin.
    assert_eq!((running.counted("ada@one.example").await)(), (3, 0));
    running.server.stop().await.unwrap();
    place.remove().await;
}
