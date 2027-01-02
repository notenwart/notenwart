// SPDX-License-Identifier: AGPL-3.0-or-later
//! Works: describing and finding them, uploading PDFs and cutting parts from them.

mod common;

use axum::http::{StatusCode, header};
use common::{Place, everywhere, page_widths, refused, sample_pdf};
use lopdf::{Document, Stream, dictionary};
use serde_json::{Value, json};

/// The titles of an answer.
fn titles(works: &Value) -> Vec<&str> {
    works.as_array().unwrap().iter().map(|work| work["title"].as_str().unwrap()).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn works_are_tidied_and_found() {
    everywhere(async |running, ada, _| {
        let march = json!({
            "title": "  Böhmischer Traum ", "composer": "Norbert Gälle", "arranger": " ", "publisher": "Rundel",
            "instrumentation": "Blasorchester", "difficulty": 3, "duration_seconds": 245, "notes": "",
            "tags": ["Polka", "polka", " Blasmusik ", ""], "society_number": "100%_1",
        });
        let (status, work) = running.api("POST", "/works", ada, march).await;
        assert_eq!(status, StatusCode::CREATED, "{work}");
        assert_eq!(
            (&work["title"], &work["arranger"], &work["notes"]),
            (&json!("Böhmischer Traum"), &Value::Null, &Value::Null)
        );
        assert_eq!(work["tags"], json!(["Polka", "Blasmusik"]));
        let id = work["id"].as_str().unwrap();
        running
            .add("/works", ada, json!({"title": "abends", "composer": "Volkslied", "tags": ["Chor", "Polka"]}))
            .await;
        for (wrong, code) in [
            (json!({"title": " "}), "title"),
            (json!({"composer": "Nobody"}), "title"),
            (json!({"title": "A", "difficulty": 7}), "difficulty"),
            (json!({"title": "A", "duration_seconds": -1}), "duration"),
        ] {
            refused(&running.api("POST", "/works", ada, wrong).await, StatusCode::UNPROCESSABLE_ENTITY, code);
        }

        let found = async |query: &str| {
            let (status, works) = running.api("GET", &format!("/works{query}"), ada, Value::Null).await;
            assert_eq!(status, StatusCode::OK, "{works}");
            titles(&works).into_iter().map(str::to_owned).collect::<Vec<_>>()
        };
        assert_eq!(found("").await, ["abends", "Böhmischer Traum"]);
        assert_eq!(found("?limit=1").await, ["abends"]);
        for query in ["traum", "G%C3%84LLE", "rundel", "blasorch", "blasmusik", "100%25_"] {
            assert_eq!(found(&format!("?q={query}")).await, ["Böhmischer Traum"], "{query}");
        }
        // What LIKE takes for more than itself is meant as it is.
        for query in ["%25%25", "_b", "%5C"] {
            assert!(found(&format!("?q={query}")).await.is_empty(), "{query}");
        }
        assert_eq!(found("?tag=Polka").await.len(), 2);
        assert_eq!(found("?tag=Polka&q=volks").await, ["abends"]);
        assert!(found("?tag=Pol").await.is_empty());

        // What is missing is cleared.
        let (status, work) = running.api("PUT", &format!("/works/{id}"), ada, json!({"title": "Traum"})).await;
        assert_eq!((status, &work["composer"], &work["tags"]), (StatusCode::OK, &Value::Null, &json!([])));
        let nowhere = format!("/works/{}", uuid::Uuid::new_v4());
        refused(&running.api("PUT", &nowhere, ada, json!({"title": "A"})).await, StatusCode::NOT_FOUND, "unknown_work");
        assert_eq!(running.api("DELETE", &format!("/works/{id}"), ada, Value::Null).await.0, StatusCode::NO_CONTENT);
        refused(
            &running.api("GET", &format!("/works/{id}"), ada, Value::Null).await,
            StatusCode::NOT_FOUND,
            "unknown_work",
        );
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn suggestions_are_what_was_written_before() {
    everywhere(async |running, ada, _| {
        for (title, composer, tags) in
            [("A", "Zelter", json!(["Chor"])), ("B", "Bach", json!(["Chor", "Advent"])), ("C", "Zelter", json!([]))]
        {
            running.add("/works", ada, json!({"title": title, "composer": composer, "tags": tags})).await;
        }
        let (_, all) = running.api("GET", "/works/suggestions", ada, Value::Null).await;
        assert_eq!(all["composers"], json!(["Zelter", "Bach"]));
        assert_eq!(all["tags"], json!(["Chor", "Advent"]));
        assert_eq!(all["arrangers"], json!([]));
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_is_uploaded_and_cut_into_parts() {
    everywhere(async |running, ada, documents| {
    let work = running.add("/works", ada, json!({"title": "Marsch/1"})).await;
    let (_, instruments) = running.api("GET", "/instruments", ada, Value::Null).await;
    let clarinet = instruments.as_array().unwrap().iter().find(|i| i["name"] == "Klarinette").unwrap()["id"].clone();

    let (status, source) = running.upload(ada, &work, "C%3A%5Calles.pdf", sample_pdf(4)).await;
    assert_eq!(status, StatusCode::CREATED, "{source}");
    assert_eq!((&source["file_name"], &source["pages"]), (&json!("alles.pdf"), &json!(4)));
    let again = running.upload(ada, &work, "again.pdf", sample_pdf(4)).await;
    refused(&again, StatusCode::CONFLICT, "uploaded_already");
    assert!(again.1["error"].as_str().unwrap().contains("alles.pdf"));
    let text = running.upload(ada, &work, "text.pdf", b"hello".to_vec()).await;
    refused(&text, StatusCode::UNPROCESSABLE_ENTITY, "not_pdf");
    let source_id = source["id"].as_str().unwrap().to_owned();

    // A picture of each page: the second is as high as the first, and twice as wide.
    let mut shapes = Vec::new();
    for page in [1, 2] {
        let (status, headers, png) = running.file(&format!("/sources/{source_id}/pages/{page}"), ada).await;
        assert_eq!((status, &headers[header::CONTENT_TYPE]), (StatusCode::OK, &"image/png".parse().unwrap()));
        assert!(headers[header::CACHE_CONTROL].to_str().unwrap().contains("immutable"));
        let of = |at: usize| f64::from(u32::from_be_bytes(png[at..at + 4].try_into().unwrap()));
        assert!(of(16) <= 300.0, "{}", of(16));
        shapes.push((of(20) / of(16)).round());
    }
    assert_eq!(shapes, [8.0, 4.0]);
    let (_, _, large) = running.file(&format!("/sources/{source_id}/pages/1?large=true"), ada).await;
    assert!(u32::from_be_bytes(large[16..20].try_into().unwrap()) > 200);
    for page in [0, 5] {
        let page = running.api("GET", &format!("/sources/{source_id}/pages/{page}"), ada, Value::Null).await;
        refused(&page, StatusCode::NOT_FOUND, "unknown_page");
    }

    let parts = format!("/works/{work}/parts");
    let cut = |label: &str, pages: Value| json!({"source": source_id, "label": label, "instrument": clarinet, "number": 1, "pages": pages});
    let (status, part) = running.api("POST", &parts, ada, cut(" Klarinette 1 ", json!([3, 1]))).await;
    assert_eq!((status, &part["label"]), (StatusCode::CREATED, &json!("Klarinette 1")), "{part}");
    let id = part["id"].as_str().unwrap().to_owned();
    let (status, headers, pdf) = running.file(&format!("/parts/{id}/file"), ada).await;
    assert_eq!((status, page_widths(&pdf)), (StatusCode::OK, vec![300, 100]));
    let named = headers[header::CONTENT_DISPOSITION].to_str().unwrap();
    assert_eq!(named, "inline; filename*=UTF-8''Marsch-1%20%E2%80%93%20Klarinette%201.pdf");
    // The same pages for somebody else are a part of their own.
    let twin = running.add(&parts, ada, cut("Klarinette 2", json!([3, 1]))).await;
    assert_eq!(documents(), (3, 0));

    let foreign = running.add("/works", ada, json!({"title": "Other"})).await;
    for (wrong, code) in [
        (cut("A", json!([])), "pages"),
        (cut("A", json!([5])), "pages"),
        (cut("A", json!([1, 1])), "pages"),
        (cut(" ", json!([1])), "label"),
        (json!({"source": source_id, "label": "A", "number": 0, "pages": [1]}), "number"),
        (json!({"source": source_id, "label": "A", "instrument": source_id, "pages": [1]}), "no_such_instrument"),
        (json!({"source": clarinet, "label": "A", "pages": [1]}), "no_such_source"),
    ] {
        refused(&running.api("POST", &parts, ada, wrong).await, StatusCode::UNPROCESSABLE_ENTITY, code);
    }
    let elsewhere = running.api("POST", &format!("/works/{foreign}/parts"), ada, cut("A", json!([1]))).await;
    refused(&elsewhere, StatusCode::UNPROCESSABLE_ENTITY, "no_such_source");

    // Another label is no other file; other pages are, and the document stays the same.
    let (_, named) = running.api("PATCH", &format!("/parts/{id}"), ada, cut("Solo", json!([3, 1]))).await;
    assert_eq!((&named["label"], &named["updated_at"]), (&json!("Solo"), &part["updated_at"]));
    let (status, changed) = running.api("PATCH", &format!("/parts/{id}"), ada, cut("Solo", json!([2]))).await;
    assert_eq!(status, StatusCode::OK, "{changed}");
    assert_ne!(changed["updated_at"], part["updated_at"]);
    assert_eq!(page_widths(&running.file(&format!("/parts/{id}/file"), ada).await.2), [200]);
    assert_eq!(page_widths(&running.file(&format!("/parts/{twin}/file"), ada).await.2), [300, 100]);
    assert_eq!(documents(), (3, 0));

    let (_, whole) = running.api("GET", &format!("/works/{work}"), ada, Value::Null).await;
    assert_eq!((whole["sources"].as_array().unwrap().len(), whole["parts"].as_array().unwrap().len()), (1, 2));
    let (_, works) = running.api("GET", "/works?q=marsch", ada, Value::Null).await;
    assert_eq!((&works[0]["sources"], &works[0]["parts"]), (&json!(1), &json!(2)));

    // A part goes alone, a work with everything.
    assert_eq!(running.api("DELETE", &format!("/parts/{id}"), ada, Value::Null).await.0, StatusCode::NO_CONTENT);
    let gone = running.api("GET", &format!("/parts/{id}/file"), ada, Value::Null).await;
    refused(&gone, StatusCode::NOT_FOUND, "unknown_part");
    assert_eq!(documents(), (2, 1));
    assert_eq!(running.api("DELETE", &format!("/works/{work}"), ada, Value::Null).await.0, StatusCode::NO_CONTENT);
    assert_eq!(documents(), (0, 3));
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn deleting_a_file_deletes_its_parts() {
    everywhere(async |running, ada, documents| {
        let mut works = Vec::new();
        for title in ["A", "B"] {
            let work = running.add("/works", ada, json!({"title": title})).await;
            let (status, source) = running.upload(ada, &work, "same.pdf", sample_pdf(2)).await;
            assert_eq!(status, StatusCode::CREATED, "{source}");
            let source = source["id"].as_str().unwrap().to_owned();
            running
                .add(&format!("/works/{work}/parts"), ada, json!({"source": source, "label": "Horn", "pages": [2]}))
                .await;
            works.push((work, source));
        }
        // The same file for two works is one document, which stays as long as one of them has it.
        assert_eq!(documents(), (3, 0));
        let (work, source) = &works[0];
        assert_eq!(
            running.api("DELETE", &format!("/sources/{source}"), ada, Value::Null).await.0,
            StatusCode::NO_CONTENT
        );
        let (_, whole) = running.api("GET", &format!("/works/{work}"), ada, Value::Null).await;
        assert_eq!((&whole["sources"], &whole["parts"]), (&json!([]), &json!([])));
        assert_eq!(documents(), (2, 1));
        let (_, other) = &works[1];
        assert_eq!(page_widths(&running.file(&format!("/sources/{other}/file"), ada).await.2), [100, 200]);
        assert_eq!(
            running.api("DELETE", &format!("/sources/{other}"), ada, Value::Null).await.0,
            StatusCode::NO_CONTENT
        );
        assert_eq!(documents(), (0, 3));
        // Uploaded again it comes out of the bin.
        let (status, source) = running.upload(ada, work, "back.pdf", sample_pdf(2)).await;
        assert_eq!(status, StatusCode::CREATED, "{source}");
        assert_eq!(documents(), (1, 2));
        let file = format!("/sources/{}/file?download=true", source["id"].as_str().unwrap());
        let (_, headers, bytes) = running.file(&file, ada).await;
        assert_eq!(bytes, sample_pdf(2));
        assert_eq!(headers[header::CONTENT_DISPOSITION], "attachment; filename*=UTF-8''back.pdf");
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn files_over_the_limit_are_refused() {
    everywhere(async |running, ada, _| {
        let work = running.add("/works", ada, json!({"title": "A"})).await;
        // More than kernoid takes elsewhere, and more than any file may have.
        let mut large = Document::load_mem(&sample_pdf(1)).unwrap();
        let filling = large.add_object(Stream::new(dictionary! {}, vec![b' '; 3 * 1024 * 1024]));
        large.trailer.set("Filling", filling);
        let mut bytes = Vec::new();
        large.save_to(&mut bytes).unwrap();
        let (status, answer) = running.upload(ada, &work, "large.pdf", bytes).await;
        assert_eq!(status, StatusCode::CREATED, "{answer}");
        let huge = running.upload(ada, &work, "huge.pdf", vec![b'%'; 200 * 1024 * 1024 + 1]).await;
        refused(&huge, StatusCode::PAYLOAD_TOO_LARGE, "too_large");
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn only_the_staff_changes_works() {
    let Some(place) = Place::new().await else { return };
    let running = place.server().await;
    let ada = running.with_library().await;
    let library = running.person(&ada, "lib@one.example", "library").await;
    let leader = running.person(&ada, "lea@one.example", "leader").await;
    let member = running.person(&ada, "mem@one.example", "member").await;
    running.organisation("Two", "two.example", "eve@two.example").await;
    let eve = running.sign_in("eve@two.example").await;

    let work = running.add("/works", &library, json!({"title": "A"})).await;
    let (status, source) = running.upload(&library, &work, "a.pdf", sample_pdf(2)).await;
    assert_eq!(status, StatusCode::CREATED, "{source}");
    let source = source["id"].as_str().unwrap();
    let cut = json!({"source": source, "label": "Horn", "pages": [1]});
    let part = running.add(&format!("/works/{work}/parts"), &library, cut.clone()).await;

    // Without an ensemble a leader leads nothing, and so sees nothing.
    assert_eq!(running.api("GET", "/works", &leader, Value::Null).await, (StatusCode::OK, json!([])));
    let one = running.api("GET", &format!("/works/{work}"), &leader, Value::Null).await;
    refused(&one, StatusCode::NOT_FOUND, "unknown_work");
    let staff_only = running.api("GET", "/works/suggestions", &leader, Value::Null).await;
    refused(&staff_only, StatusCode::FORBIDDEN, "needs_staff");
    for (path, code) in [
        ("/works".to_owned(), "needs_leader"),
        ("/works/suggestions".into(), "needs_staff"),
        (format!("/works/{work}"), "needs_leader"),
        (format!("/sources/{source}/file"), "needs_leader"),
        (format!("/sources/{source}/pages/1"), "needs_leader"),
    ] {
        assert_eq!(running.api("GET", &path, &library, Value::Null).await.0, StatusCode::OK, "{path}");
        refused(&running.api("GET", &path, &member, Value::Null).await, StatusCode::FORBIDDEN, code);
        refused(&running.api("GET", &path, &eve, Value::Null).await, StatusCode::CONFLICT, "not_set_up");
        assert_eq!(running.api("GET", &path, "", Value::Null).await.0, StatusCode::UNAUTHORIZED);
    }
    for (method, path, body) in [
        ("POST", "/works".to_owned(), json!({"title": "B"})),
        ("PUT", format!("/works/{work}"), json!({"title": "B"})),
        ("DELETE", format!("/works/{work}"), Value::Null),
        ("DELETE", format!("/sources/{source}"), Value::Null),
        ("POST", format!("/works/{work}/parts"), cut.clone()),
        ("PATCH", format!("/parts/{part}"), cut),
        ("DELETE", format!("/parts/{part}"), Value::Null),
    ] {
        for token in [&leader, &member] {
            let answer = running.api(method, &path, token, body.clone()).await;
            refused(&answer, StatusCode::FORBIDDEN, "needs_staff");
        }
        refused(&running.api(method, &path, &eve, body.clone()).await, StatusCode::CONFLICT, "not_set_up");
        assert_eq!(running.api(method, &path, "", body).await.0, StatusCode::UNAUTHORIZED, "{path}");
    }
    for token in [&leader, &member] {
        refused(&running.upload(token, &work, "b.pdf", sample_pdf(1)).await, StatusCode::FORBIDDEN, "needs_staff");
    }
    for token in [&leader, &member] {
        let file = running.api("GET", &format!("/parts/{part}/file"), token, Value::Null).await;
        refused(&file, StatusCode::NOT_FOUND, "unknown_part");
    }
    for path in [format!("/sources/{source}/file"), format!("/sources/{source}/pages/1")] {
        let file = running.api("GET", &path, &leader, Value::Null).await;
        refused(&file, StatusCode::NOT_FOUND, "unknown_source");
    }
    // aktujo's own interface shows them nothing either.
    assert_eq!((running.counted("lib@one.example").await)(), (2, 0));
    assert_eq!((running.counted("lea@one.example").await)(), (0, 0));
    assert_eq!((running.counted("mem@one.example").await)(), (0, 0));

    // With a library of their own, others still find nothing of this one.
    let eve_id = running.account("eve@two.example").await;
    let tenant = running.identity().account(eve_id).await.unwrap().tenant;
    let administrator = kernoid_accounts::role::Role::tenant_admin();
    let principal = kernoid_accounts::role::Principal::Account(eve_id);
    running.identity().grant_role(tenant, principal, &administrator, "test").await.unwrap();
    let theirs = json!({"name": "Theirs", "language": "en"});
    let (status, answer) = running.api("POST", "/library", &eve, theirs).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{answer}");
    let (_, works) = running.api("GET", "/works", &eve, Value::Null).await;
    assert_eq!(works, json!([]));
    let title = json!({"title": "Mine"});
    for (method, path, body, code) in [
        ("GET", format!("/works/{work}"), Value::Null, "unknown_work"),
        ("PUT", format!("/works/{work}"), title, "unknown_work"),
        ("DELETE", format!("/works/{work}"), Value::Null, "unknown_work"),
        ("GET", format!("/sources/{source}/file"), Value::Null, "unknown_source"),
        ("GET", format!("/sources/{source}/pages/1"), Value::Null, "unknown_source"),
        ("DELETE", format!("/sources/{source}"), Value::Null, "unknown_source"),
        ("GET", format!("/parts/{part}/file"), Value::Null, "unknown_part"),
        ("DELETE", format!("/parts/{part}"), Value::Null, "unknown_part"),
    ] {
        refused(&running.api(method, &path, &eve, body).await, StatusCode::NOT_FOUND, code);
    }
    refused(&running.upload(&eve, &work, "b.pdf", sample_pdf(1)).await, StatusCode::NOT_FOUND, "unknown_work");
    running.server.stop().await.unwrap();
    place.remove().await;
}
