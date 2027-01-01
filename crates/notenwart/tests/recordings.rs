// SPDX-License-Identifier: AGPL-3.0-or-later
//! Recordings: who hears them, who adds them, and that a player can jump in them.

mod common;

use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use common::{API, HOST, band::Band, refused, until};
use serde_json::{Value, json};
use tower::ServiceExt;

/// A second of silence, as WAV.
fn silence(sample: u8) -> Vec<u8> {
    let data = vec![sample; 8000];
    let mut wav = b"RIFF".to_vec();
    wav.extend(u32::try_from(36 + data.len()).unwrap().to_le_bytes());
    wav.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x40\x1f\0\0\x01\0\x08\0data");
    wav.extend(u32::try_from(data.len()).unwrap().to_le_bytes());
    wav.extend(data);
    wav
}

async fn ask(band: &Band, method: &str, path: &str, name: &str, range: &str, body: Vec<u8>) -> (StatusCode, Value) {
    let (status, _, bytes) = heard(band, method, path, name, range, body).await;
    (status, serde_json::from_slice(&bytes).unwrap_or_default())
}

async fn heard(
    band: &Band,
    method: &str,
    path: &str,
    name: &str,
    range: &str,
    body: Vec<u8>,
) -> (StatusCode, String, Vec<u8>) {
    let mut request = Request::builder()
        .method(method)
        .uri(format!("{API}{path}"))
        .header(header::HOST, HOST)
        .header(header::AUTHORIZATION, format!("Bearer {}", band.tokens[name]));
    if !range.is_empty() {
        request = request.header(header::RANGE, range);
    }
    let answer = band.running.app.clone().oneshot(request.body(Body::from(body)).unwrap()).await.unwrap();
    let said = answer.headers().get(header::CONTENT_RANGE).map(|said| said.to_str().unwrap().to_owned());
    let status = answer.status();
    let bytes = axum::body::to_bytes(answer.into_body(), usize::MAX).await.unwrap();
    (status, said.unwrap_or_default(), bytes.into())
}

#[tokio::test(flavor = "multi_thread")]
async fn whoever_plays_a_work_hears_its_recordings() {
    let Some(mut band) = Band::new().await else { return };
    let to = format!("/works/{}/recordings", band.work);
    let add = |title: &str, more: &str| format!("{to}?name=a.wav&title={title}&origin=recorded&{more}");
    let whole = add("Concert", "kind=full");

    // The staff and whoever leads an ensemble with the work add them.
    let (status, concert) = ask(&band, "POST", &whole, "lea", "", silence(128)).await;
    assert_eq!(status, StatusCode::CREATED, "{concert}");
    let slow = add("Slow", &format!("kind=practice&part={}&duration_seconds=1", band.parts["Horn 1"]));
    let (status, slow) = ask(&band, "POST", &slow, "lib", "", silence(127)).await;
    assert_eq!((status, &slow["part"]), (StatusCode::CREATED, &json!(band.parts["Horn 1"])), "{slow}");
    for (name, status, code) in [
        ("hana", StatusCode::FORBIDDEN, "needs_leader"),
        ("otto", StatusCode::NOT_FOUND, "unknown_work"),
        ("nora", StatusCode::FORBIDDEN, "needs_leader"),
    ] {
        refused(&ask(&band, "POST", &whole, name, "", silence(1)).await, status, code);
    }
    refused(&ask(&band, "POST", &whole, "lib", "", silence(128)).await, StatusCode::CONFLICT, "uploaded_already");
    let page = b"<html><script>alert(1)</script>".to_vec();
    refused(&ask(&band, "POST", &whole, "lib", "", page).await, StatusCode::UNPROCESSABLE_ENTITY, "not_audio");

    // Everyone who sees any part hears all of them, once aktujo knows; nobody else learns that there are any.
    let path = format!("/recordings/{}", concert["id"].as_str().unwrap());
    let file = format!("{path}/file");
    let hears = async |band: &Band, name: &str, yes: bool| {
        let listed = ask(band, "GET", &to, name, "", vec![]).await;
        if yes {
            assert_eq!(listed.0, StatusCode::OK, "{name}");
            assert_eq!(listed.1.as_array().unwrap().len(), 2, "{name}");
            until("the space follows", async || heard(band, "GET", &file, name, "", vec![]).await.0 == StatusCode::OK)
                .await;
        } else {
            refused(&listed, StatusCode::NOT_FOUND, "unknown_work");
            let answer = ask(band, "GET", &file, name, "", vec![]).await;
            refused(&answer, StatusCode::NOT_FOUND, "unknown_recording");
        }
    };
    for name in ["ada", "lib", "lea", "hana", "hugo", "tina"] {
        hears(&band, name, true).await;
    }
    for name in ["sam", "nora", "otto"] {
        hears(&band, name, false).await;
    }

    // Some of the bytes, as a player asks for them.
    let all = silence(128);
    let part = async |range: &str| heard(&band, "GET", &file, "hana", range, vec![]).await;
    assert_eq!(part("").await, (StatusCode::OK, String::new(), all.clone()));
    let size = all.len();
    let some = (StatusCode::PARTIAL_CONTENT, format!("bytes 4-43/{size}"), all[4..44].to_vec());
    assert_eq!(part("bytes=4-43").await, some);
    let end =
        (StatusCode::PARTIAL_CONTENT, format!("bytes {}-{}/{size}", size - 10, size - 1), all[size - 10..].to_vec());
    assert_eq!(part("bytes=-10").await, end);
    assert_eq!(part(&format!("bytes={size}-")).await.0, StatusCode::RANGE_NOT_SATISFIABLE);

    // Whoever only hears it changes nothing.
    let about = json!({"title": "Concert 2027", "kind": "full", "origin": "recorded"});
    refused(
        &band.running.api("PATCH", &path, &band.tokens["hana"], about.clone()).await,
        StatusCode::FORBIDDEN,
        "needs_leading",
    );
    refused(&ask(&band, "DELETE", &path, "hana", "", vec![]).await, StatusCode::FORBIDDEN, "needs_leading");
    refused(&ask(&band, "DELETE", &path, "otto", "", vec![]).await, StatusCode::NOT_FOUND, "unknown_recording");
    let (status, renamed) = band.running.api("PATCH", &path, &band.tokens["lea"], about).await;
    assert_eq!((status, &renamed["title"]), (StatusCode::OK, &json!("Concert 2027")));

    // Whoever plays it no more hears it no more, through aktujo's interface neither.
    let document: String = sqlx::query_scalar("SELECT document FROM notenwart.recordings WHERE kind = 'full'")
        .fetch_one(&mut band.db)
        .await
        .unwrap();
    assert!(band.is_shown("hana", &document).await);
    assert!(!band.is_shown("sam", &document).await);
    band.member("hana", false, &[]).await;
    hears(&band, "hana", false).await;
    until("the space follows", async || !band.is_shown("hana", &document).await).await;
    assert!(band.is_shown("hugo", &document).await);

    // Deleted by a leader, it is in the bin and gone for everyone.
    assert_eq!(ask(&band, "DELETE", &path, "lea", "", vec![]).await.0, StatusCode::NO_CONTENT);
    refused(&ask(&band, "GET", &file, "hugo", "", vec![]).await, StatusCode::NOT_FOUND, "unknown_recording");
    until("the space follows", async || !band.is_shown("hugo", &document).await).await;
    // The same file again comes out of the bin.
    let (status, again) = ask(&band, "POST", &whole, "lea", "", silence(128)).await;
    assert_eq!(status, StatusCode::CREATED, "{again}");
    band.end().await;
}

/// What someone without an account gets at an address: the status, the type, how it is given, and the bytes.
async fn given(band: &Band, path: &str) -> (StatusCode, String, String, Vec<u8>) {
    let answer = band.running.answer("GET", path, "", Value::Null).await;
    let said = |name| answer.headers().get(name).map_or("", |said| said.to_str().unwrap()).to_owned();
    let (status, media_type, disposition) =
        (answer.status(), said(header::CONTENT_TYPE), said(header::CONTENT_DISPOSITION));
    let bytes = axum::body::to_bytes(answer.into_body(), usize::MAX).await.unwrap();
    (status, media_type, disposition, bytes.into())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_link_of_aktujo_to_view_shows_a_part_and_gives_no_recording() {
    let Some(mut band) = Band::new().await else { return };
    let path = format!("/works/{}/recordings?name=a.wav&title=Concert&origin=recorded&kind=full", band.work);
    let (status, concert) = ask(&band, "POST", &path, "lib", "", silence(128)).await;
    assert_eq!(status, StatusCode::CREATED, "{concert}");
    let document = "SELECT document FROM notenwart.parts WHERE id = $1::uuid
        UNION ALL SELECT document FROM notenwart.recordings WHERE id = $1::uuid";
    let mut links = Vec::new();
    for (id, by) in [(band.parts["Horn 1"].as_str(), "ada"), (concert["id"].as_str().unwrap(), "lib")] {
        let document: String = sqlx::query_scalar(document).bind(id).fetch_one(&mut band.db).await.unwrap();
        let path = format!("/aktujo/api/v1/spaces/{}/documents/{document}/links", band.space);
        // In the library the staff makes them, and no member.
        let refused = band.running.send("POST", &path, &band.tokens["hana"], json!({"download": true})).await;
        assert_eq!(refused.0, StatusCode::FORBIDDEN, "{}", refused.1);
        for download in [false, true] {
            let (status, link) =
                band.running.send("POST", &path, &band.tokens[by], json!({"download": download})).await;
            assert_eq!(status, StatusCode::OK, "{link}");
            links.push(link["path"].as_str().unwrap().to_owned());
        }
    }
    let [view_part, load_part, view_recording, load_recording] = links.try_into().unwrap();

    // To view: the part is shown, the recording is named and not given.
    let (status, media_type, disposition, pdf) = given(&band, &format!("{view_part}/0/0")).await;
    assert_eq!((status, media_type.as_str()), (StatusCode::OK, "application/pdf"));
    assert!(disposition.starts_with("inline") && pdf.starts_with(b"%PDF"), "{disposition}");
    assert_eq!(given(&band, &view_recording).await.0, StatusCode::OK);
    let (status, _, _, page) = given(&band, &format!("{view_recording}/0/0")).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(!page.starts_with(b"RIFF"));

    // To download: both are given, as files.
    for (link, begins) in [(load_part, b"%PDF"), (load_recording, b"RIFF")] {
        let (status, _, disposition, file) = given(&band, &format!("{link}/0/0")).await;
        assert_eq!(status, StatusCode::OK, "{link}");
        assert!(disposition.starts_with("attachment") && file.starts_with(begins), "{disposition}");
    }
    band.end().await;
}
