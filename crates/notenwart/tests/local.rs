// SPDX-License-Identifier: AGPL-3.0-or-later
//! notenwart on one device: who gets an answer, what there is without other people, and the program as its app starts it.

mod common;

use std::{
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
};

use aktujo_service::Reader;
use axum::{
    body::Body,
    http::{HeaderMap, Request, StatusCode},
};
use common::{API, Alone, page_widths, pages_with_text, refused, sample_pdf, silence, until};
use notenwart::local::{Code, Key, Local, Start};
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

/// A place for a folder that is there only for the test.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        Self(std::env::temp_dir().join(format!("notenwart-local-{}", Uuid::new_v4().simple())))
    }

    async fn open(&self) -> Alone {
        Alone::at(self.0.clone()).await
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

async fn send(
    alone: &Alone,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: Vec<u8>,
) -> (StatusCode, HeaderMap, Vec<u8>) {
    let mut request = Request::builder().method(method).uri(path);
    if !headers.iter().any(|(name, _)| *name == "host") {
        request = request.header("host", &alone.client.host);
    }
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let answer = alone.client.app.clone().oneshot(request.body(Body::from(body)).unwrap()).await.unwrap();
    let (parts, body) = answer.into_parts();
    (parts.status, parts.headers, axum::body::to_bytes(body, usize::MAX).await.unwrap().into())
}

#[tokio::test(flavor = "multi_thread")]
async fn nobody_else_gets_an_answer() {
    let folder = Folder::new();
    let alone = folder.open().await;
    for path in ["/status", "/works", "/ensembles", "/system", "/music", "/people"] {
        let answer = alone.client.api("GET", path, "made-up", Value::Null).await;
        refused(&answer, StatusCode::UNAUTHORIZED, "local_closed");
    }
    for (path, body) in [("/local/session", json!({ "secret": "5ec4e8" })), ("/local/browser", Value::Null)] {
        refused(&alone.client.api("POST", path, "", body).await, StatusCode::UNAUTHORIZED, "local_closed");
    }

    let token = format!("Bearer {}", alone.token);
    let own = ("authorization", token.as_str());
    let status = format!("{API}/status");
    assert_eq!(send(&alone, "GET", &status, &[own], vec![]).await.0, StatusCode::OK);
    // A page whose own name leads to this device, and one that changes something from elsewhere.
    let named = [own, ("host", "evil.example:8049")];
    assert_eq!(send(&alone, "GET", &status, &named, vec![]).await.0, StatusCode::MISDIRECTED_REQUEST);
    for foreign in [("origin", "http://127.0.0.1:9000"), ("sec-fetch-site", "same-site")] {
        let path = format!("{API}/local/browser");
        assert_eq!(send(&alone, "POST", &path, &[own, foreign], vec![]).await.0, StatusCode::FORBIDDEN);
    }
    alone.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_link_opens_the_web_app_once() {
    let folder = Folder::new();
    let alone = folder.open().await;
    let (_, link) = alone.client.api("POST", "/local/browser", &alone.token, Value::Null).await;
    let code = link["path"].as_str().unwrap().strip_prefix("/notenwart/#open=").unwrap();
    let open = async || {
        let body = json!({ "code": code }).to_string().into_bytes();
        send(&alone, "POST", &format!("{API}/local/open"), &[("content-type", "application/json")], body).await
    };
    let (status, headers, _) = open().await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let cookie = headers["set-cookie"].to_str().unwrap();
    assert!(cookie.contains("; HttpOnly; SameSite=Strict"));
    let cookie = cookie.split(';').next().unwrap();
    let (status, _, _) = send(&alone, "GET", &format!("{API}/status"), &[("cookie", cookie)], vec![]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(open().await.0, StatusCode::UNAUTHORIZED);
    alone.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn one_person_has_a_library_without_others() {
    let folder = Folder::new();
    let alone = folder.open().await;
    let (client, token) = (&alone.client, &alone.token);
    let (_, before) = client.api("GET", "/status", token, Value::Null).await;
    assert_eq!(
        (&before["local"], &before["account"]["name"], &before["library"]["name"], &before["library"]["role"]),
        (&json!(true), &json!("Ada"), &json!("Mine"), &json!("admin"))
    );
    let account = before["account"]["id"].as_str().unwrap();
    let band = client.add("/ensembles", token, json!({ "name": "Band" })).await;
    for (method, path, body) in [
        ("GET", "/people", Value::Null),
        ("POST", "/people", json!({ "name": "Bea", "address": "bea@one.example", "role": "member" })),
        ("PATCH", &format!("/people/{account}"), json!({ "role": "member" })),
        ("DELETE", &format!("/people/{account}"), Value::Null),
        ("GET", "/system", Value::Null),
        ("POST", "/system/notice", Value::Null),
        ("GET", &format!("/ensembles/{band}/guest-links"), Value::Null),
        ("GET", &format!("/ensembles/{band}/grants"), Value::Null),
    ] {
        refused(&client.api(method, path, token, body).await, StatusCode::NOT_FOUND, "server_only");
    }
    let work = client.add("/works", token, json!({ "title": "Kaiserwalzer" })).await;
    let (status, source) = client.upload(token, &work, "All.pdf", sample_pdf(3)).await;
    assert_eq!(status, StatusCode::CREATED, "{source}");
    let old = alone.token.clone();
    alone.close().await;

    // Everything is there the next time, and the person the same.
    let alone = folder.open().await;
    let (client, token) = (&alone.client, &alone.token);
    let ended = client.api("GET", "/status", &old, Value::Null).await;
    refused(&ended, StatusCode::UNAUTHORIZED, "local_closed");
    let (_, again) = client.api("GET", &format!("/works/{work}"), token, Value::Null).await;
    assert_eq!((&again["work"]["title"], again["sources"].as_array().unwrap().len()), (&json!("Kaiserwalzer"), 1));
    assert_eq!(client.api("GET", "/status", token, Value::Null).await.1, before);
    alone.close().await;
    for plain in ["Kaiserwalzer", "Ada", "Mine", "%PDF"] {
        assert!(!holds(&folder.0, plain.as_bytes()), "{plain} can be read in the folder");
    }
}

/// What the service tests try with many people on a server, by one person alone.
#[tokio::test(flavor = "multi_thread")]
async fn one_person_plays_marks_lends_and_listens() {
    let folder = Folder::new();
    let alone = folder.open().await;
    let (client, token) = (&alone.client, &alone.token);
    let get = async |path: &str| {
        let (status, answer) = client.api("GET", path, token, Value::Null).await;
        assert_eq!(status, StatusCode::OK, "{path}: {answer}");
        answer
    };
    let change = async |method: &str, path: &str, body: Value| {
        let (status, answer) = client.api(method, path, token, body).await;
        assert!(status.is_success(), "{method} {path}: {status} {answer}");
        answer
    };

    let march = client.add("/works", token, json!({ "title": "March", "duration_seconds": 120 })).await;
    let horn = get("/instruments").await.as_array().unwrap()[0]["id"].clone();
    let text = pages_with_text(&[&[(60.0, 40.0, 11.0, "Posaune")], &[(60.0, 40.0, 11.0, "1. Trompete in B")]]);
    let (_, source) = client.upload(token, &march, "All.pdf", text).await;
    let proposals = format!("/sources/{}/proposals", source["id"].as_str().unwrap());
    // What is uploaded is read here, too.
    until("reading the file", async || {
        let (status, found) = client.api("GET", &proposals, token, Value::Null).await;
        status == StatusCode::OK && found.as_array().unwrap().len() == 2
    })
    .await;
    let cut = json!({ "source": source["id"], "label": "Horn 1", "instrument": horn, "number": 1, "pages": [2] });
    let part = client.add(&format!("/works/{march}/parts"), token, cut).await;

    // Whoever is alone leads: they see every part without being put into the ensemble.
    let band = client.add("/ensembles", token, json!({ "name": "Band" })).await;
    change("POST", &format!("/ensembles/{band}/works"), json!({ "works": [march] })).await;
    let programme = client.add(&format!("/ensembles/{band}/programmes"), token, json!({ "name": "Spring" })).await;
    let items = json!({ "items": [{ "kind": "work", "work": march }, { "kind": "break", "label": "Interval" }] });
    let ordered = change("PUT", &format!("/programmes/{programme}/items"), items).await;
    let music = get("/music").await;
    assert_eq!(music[0]["works"][0]["parts"][0]["id"], json!(part));
    assert_eq!(music[0]["programmes"][0], ordered);
    assert_eq!(get(&format!("/ensembles/{band}")).await["ensemble"]["manages"], json!(true));

    let stroke = json!({ "tool": "pen", "colour": "#1d2b45", "width": 0.004, "points": [[0.1, 0.1], [0.2, 0.2]] });
    for path in [format!("/parts/{part}/markings"), format!("/parts/{part}/markings/{band}")] {
        let before = client.api("PUT", &path, token, json!({ "pages": { "1": [stroke] }, "since": null })).await;
        assert!(before.0.is_success(), "{path}: {}", before.1);
    }
    assert_eq!(get(&format!("/parts/{part}/markings")).await.as_array().unwrap().len(), 2);
    let (status, _, printed) = client.file(&format!("/parts/{part}/marked"), token).await;
    assert_eq!((status, page_widths(&printed)), (StatusCode::OK, vec![595]));

    let loans = format!("/works/{march}/loans");
    let loan = client.add(&loans, token, json!({ "item": "Horn 1", "borrower_name": "Karl" })).await;
    client.add(&loans, token, json!({ "item": "Score", "borrower": get("/status").await["account"]["id"] })).await;
    assert_eq!(get("/loans").await.as_array().unwrap().len(), 2);
    assert_eq!(get("/music/loans").await[0]["borrower_name"], json!("Ada"));
    assert_eq!(client.api("DELETE", &format!("/loans/{loan}"), token, Value::Null).await.0, StatusCode::NO_CONTENT);

    let bearer = format!("Bearer {token}");
    let path = format!("{API}/works/{march}/recordings?name=a.wav&title=Concert&origin=recorded&kind=full");
    let (status, _, made) = send(&alone, "POST", &path, &[("authorization", &bearer)], silence(128)).await;
    assert_eq!(status, StatusCode::CREATED, "{}", String::from_utf8_lossy(&made));
    let made: Value = serde_json::from_slice(&made).unwrap();
    let path = format!("{API}/recordings/{}/file", made["id"].as_str().unwrap());
    let some = [("authorization", bearer.as_str()), ("range", "bytes=0-3")];
    let (status, _, heard) = send(&alone, "GET", &path, &some, vec![]).await;
    assert_eq!((status, heard.as_slice()), (StatusCode::PARTIAL_CONTENT, b"RIFF".as_slice()));

    change("PATCH", "/library", json!({ "pictures": false })).await;
    assert_eq!(get("/status").await["library"]["pictures"], json!(false));
    alone.close().await;
}

fn holds(path: &Path, what: &[u8]) -> bool {
    std::fs::read_dir(path).unwrap().any(|entry| {
        let path = entry.unwrap().path();
        if path.is_dir() {
            return holds(&path, what);
        }
        std::fs::read(path).unwrap().windows(what.len()).any(|window| window == what)
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_is_one_programs_and_opens_with_its_key() {
    let folder = Folder::new();
    let alone = folder.open().await;
    let code =
        async |start: Start| Local::open(start, Reader::text_layer(), |_| {}).await.err().map(|failed| failed.code);
    assert_eq!(code(Alone::start(&folder.0)).await, Some(Code::InUse));
    alone.close().await;
    assert_eq!(code(Start { key: Key::Given([8; 32]), ..Alone::start(&folder.0) }).await, Some(Code::Key));
    folder.open().await.close().await;
}

/// The program, as its app starts it.
struct Program {
    child: Child,
    said: BufReader<std::process::ChildStdout>,
}

impl Program {
    fn start(folder: &Folder, port: u16) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_notenwart"))
            .args(["local", "--app", "--port", &port.to_string(), "--dir"])
            .arg(&folder.0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let said = BufReader::new(child.stdout.take().unwrap());
        Self { child, said }
    }

    fn greet(&mut self, greeting: &Value) {
        writeln!(self.child.stdin.as_mut().unwrap(), "{greeting}").unwrap();
    }

    fn hear(&mut self) -> Value {
        let mut line = String::new();
        self.said.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap_or(Value::Null)
    }
}

#[test]
fn an_app_starts_it_and_closing_the_input_ends_it() {
    let folder = Folder::new();
    let (secret, key) = ("ab".repeat(32), "cd".repeat(32));
    let greeting = json!({ "secret": secret, "key": key, "name": "Ada", "library": "Mine", "language": "pl" });
    let mut program = Program::start(&folder, 0);
    assert_eq!(program.hear(), json!({ "state": "starting" }));
    program.greet(&greeting);
    let ready = program.hear();
    assert_eq!((&ready["state"], &ready["version"]), (&json!("ready"), &json!(env!("CARGO_PKG_VERSION"))));
    let port = u16::try_from(ready["port"].as_u64().unwrap()).unwrap();
    assert!(std::net::TcpStream::connect(("127.0.0.1", port)).is_ok());

    for (port, folder, code) in [(port, Folder::new(), "port"), (0, Folder(folder.0.clone()), "in_use")] {
        let mut second = Program::start(&folder, port);
        second.hear();
        second.greet(&greeting);
        let failed = second.hear();
        assert_eq!((&failed["state"], &failed["code"]), (&json!("failed"), &json!(code)));
        assert!(!second.child.wait().unwrap().success());
        // Not its to remove.
        if code == "in_use" {
            std::mem::forget(folder);
        }
    }

    drop(program.child.stdin.take());
    assert!(program.child.wait().unwrap().success());
    assert!(std::net::TcpStream::connect(("127.0.0.1", port)).is_err());
}
