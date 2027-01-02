// SPDX-License-Identifier: AGPL-3.0-or-later
//! Setting up a library, its people and their roles.

mod common;

use std::{collections::BTreeMap, time::Duration};

use aktujo_server::Program;
use aktujo_service::Reader;
use axum::http::{StatusCode, header};
use common::{Place, Running, refused};
use serde_json::{Value, json};
use tokio_util::sync::CancellationToken;

/// The persons in the group of the staff, as the server sees it.
async fn staff(running: &Running, tenant: &str) -> usize {
    let organisation = running.server.organisations().get(tenant).await.unwrap();
    let count = tokio::task::spawn_blocking(move || {
        let workspace = organisation.lock();
        let space = workspace.spaces().unwrap()[0].id.clone();
        let server = workspace.members(&space).unwrap().into_iter().find(|member| member.you).unwrap().person;
        let groups = workspace.groups(&space).unwrap();
        assert_eq!(groups.len(), 1);
        groups[0].persons.iter().filter(|person| person.to_string() != server).count()
    });
    count.await.unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn an_admin_sees_the_steps_and_tries_a_notice() {
    let Some(place) = Place::new().await else { return };
    let running = place.server().await;
    let ada = running.with_library().await;
    let lib = running.person(&ada, "lib@one.example", "library").await;
    for (method, path, body) in [
        ("GET", "/system", Value::Null),
        ("PUT", "/system/steps/backups", json!({"done": true})),
        ("POST", "/system/notice", Value::Null),
    ] {
        refused(&running.api(method, path, &lib, body).await, StatusCode::FORBIDDEN, "needs_admin");
    }
    let steps = async || {
        let (status, system) = running.api("GET", "/system", &ada, Value::Null).await;
        assert_eq!((status, &system["people"], &system["mail"]), (StatusCode::OK, &json!(2), &json!(false)));
        let steps = system["steps"].as_array().unwrap().iter().filter(|step| step["done"] == true);
        steps.map(|step| step["step"].as_str().unwrap().to_owned()).collect::<Vec<_>>()
    };
    assert_eq!(steps().await, ["people"]);
    let tick = async |step: &str, done: bool| {
        running.api("PUT", &format!("/system/steps/{step}"), &ada, json!({"done": done})).await
    };
    for _ in 0..2 {
        assert_eq!(tick("backups", true).await.0, StatusCode::NO_CONTENT);
    }
    running.add("/ensembles", &ada, json!({"name": "Band"})).await;
    assert_eq!(steps().await, ["ensembles", "people", "backups"]);
    assert_eq!(tick("backups", false).await.0, StatusCode::NO_CONTENT);
    assert_eq!(steps().await, ["ensembles", "people"]);
    refused(&tick("music", true).await, StatusCode::UNPROCESSABLE_ENTITY, "step");

    let inbox = async |token: &str| {
        let (_, inbox) = running.send("GET", "/v1/account/notifications", token, Value::Null).await;
        inbox["notices"].as_array().unwrap().iter().filter(|notice| notice["program"] == "notenwart").count()
    };
    assert_eq!(running.api("POST", "/system/notice", &ada, Value::Null).await.0, StatusCode::NO_CONTENT);
    assert_eq!((inbox(&ada).await, inbox(&lib).await), (1, 0));
    running.server.stop().await.unwrap();

    // On a server without https, to try notenwart, they come too.
    let mut settings = place.settings();
    settings.server.public_url = settings.server.public_url.replace("https:", "http:");
    let running = place.start_with(settings).await;
    let answer = running.api("POST", "/system/notice", &ada, Value::Null).await;
    assert_eq!(answer.0, StatusCode::NO_CONTENT, "{}", answer.1);
    running.server.stop().await.unwrap();
    place.remove().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_administrator_sets_the_library_up_once() {
    let Some(place) = Place::new().await else { return };
    let running = place.server().await;
    assert_eq!(running.api("GET", "/status", "", Value::Null).await.0, StatusCode::UNAUTHORIZED);

    let ada = running.sign_in("ada@one.example").await;
    let (_, status) = running.api("GET", "/status", &ada, Value::Null).await;
    assert_eq!(
        (&status["set_up"], &status["may_set_up"], &status["library"]),
        (&json!(false), &json!(true), &Value::Null)
    );
    refused(&running.api("GET", "/people", &ada, Value::Null).await, StatusCode::CONFLICT, "not_set_up");
    let nameless = json!({"name": " ", "language": "de"});
    refused(&running.api("POST", "/library", &ada, nameless).await, StatusCode::UNPROCESSABLE_ENTITY, "name");

    let library = json!({"name": "Notes", "language": "de"});
    assert_eq!(running.api("POST", "/library", &ada, library.clone()).await.0, StatusCode::NO_CONTENT);
    refused(&running.api("POST", "/library", &ada, library).await, StatusCode::CONFLICT, "set_up_already");
    let (_, status) = running.api("GET", "/status", &ada, Value::Null).await;
    assert_eq!(
        status["library"],
        json!({"name": "Notes", "language": "de", "role": "admin", "pictures": true, "logo": null})
    );
    assert_eq!(status["may_set_up"], json!(false));

    let (_, instruments) = running.api("GET", "/instruments", &ada, Value::Null).await;
    let instruments = instruments.as_array().unwrap();
    assert_eq!(instruments.len(), 39);
    let clarinet = instruments.iter().find(|i| i["name"] == "Klarinette").unwrap();
    assert_eq!((&clarinet["family"], &clarinet["transposition"]), (&json!("Holzbläser"), &json!("B")));

    // It is all there after a restart.
    running.server.stop().await.unwrap();
    let running = place.start().await;
    let ada = running.sign_in("ada@one.example").await;
    let (_, status) = running.api("GET", "/status", &ada, Value::Null).await;
    assert_eq!(status["library"]["role"], json!("admin"));
    running.server.stop().await.unwrap();
    place.remove().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_library_is_in_polish_though_kernoid_is_not() {
    let Some(place) = Place::new().await else { return };
    let running = place.server().await;
    let ada = running.sign_in("ada@one.example").await;
    let library = json!({"name": "Nuty", "language": "pl"});
    let (status, answer) = running.api("POST", "/library", &ada, library).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{answer}");
    let (_, status) = running.api("GET", "/status", &ada, Value::Null).await;
    assert_eq!(status["library"]["language"], json!("pl"));
    let (_, instruments) = running.api("GET", "/instruments", &ada, Value::Null).await;
    let clarinet = instruments.as_array().unwrap().iter().find(|i| i["name"] == "Klarnet").unwrap();
    assert_eq!((&clarinet["family"], &clarinet["transposition"]), (&json!("Dęte drewniane"), &json!("B")));
    running.server.stop().await.unwrap();
    place.remove().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organisations_do_not_see_each_other() {
    let Some(place) = Place::new().await else { return };
    let running = place.server().await;
    let ada = running.with_library().await;
    running.organisation("Two", "two.example", "eve@two.example").await;
    let eve = running.sign_in("eve@two.example").await;
    let (_, status) = running.api("GET", "/status", &eve, Value::Null).await;
    // Not even that One has a library; and an account without rights sets none up.
    assert_eq!((&status["set_up"], &status["may_set_up"]), (&json!(false), &json!(false)));
    let library = json!({"name": "Notes", "language": "en"});
    refused(&running.api("POST", "/library", &eve, library).await, StatusCode::FORBIDDEN, "needs_administrator");

    let new = json!({"name": "Eve", "address": "eve@two.example", "role": "member"});
    refused(&running.api("POST", "/people", &ada, new).await, StatusCode::CONFLICT, "address_in_use");
    let eve = running.account("eve@two.example").await;
    let link = running.api("POST", &format!("/people/{eve}/link"), &ada, Value::Null).await;
    refused(&link, StatusCode::NOT_FOUND, "unknown_person");
    running.server.stop().await.unwrap();
    place.remove().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn people_come_change_and_go() {
    let Some(place) = Place::new().await else { return };
    let running = place.server().await;
    let ada = running.with_library().await;
    let tenant = running.identity().account(running.account("ada@one.example").await).await.unwrap().tenant.to_string();
    assert_eq!(staff(&running, &tenant).await, 1);

    // One of the organisation's domain, one from elsewhere: both sign in with their address.
    let bob = running.person(&ada, "bob@one.example", "library").await;
    let cem = running.person(&ada, "cem@mail.example", "member").await;
    assert_eq!(staff(&running, &tenant).await, 2);
    let twice = json!({"name": "Bob", "address": "Bob@one.example", "role": "member"});
    refused(&running.api("POST", "/people", &ada, twice).await, StatusCode::CONFLICT, "already_there");

    let (_, people) = running.api("GET", "/people", &bob, Value::Null).await;
    let people = people.as_array().unwrap();
    let roles: Vec<_> = people.iter().map(|p| (p["address"].as_str().unwrap(), p["role"].as_str().unwrap())).collect();
    assert_eq!(roles, [("ada@one.example", "admin"), ("bob@one.example", "library"), ("cem@mail.example", "member")]);

    // Members see nobody, and only admins change anything.
    refused(&running.api("GET", "/people", &cem, Value::Null).await, StatusCode::FORBIDDEN, "needs_staff");
    let new = json!({"name": "Dan", "address": "dan@one.example", "role": "admin"});
    refused(&running.api("POST", "/people", &bob, new).await, StatusCode::FORBIDDEN, "needs_admin");
    let ada_id = running.account("ada@one.example").await;
    let bob_id = running.account("bob@one.example").await;
    let cem_id = running.account("cem@mail.example").await;
    let admin = json!({"role": "admin"});
    let myself = running.api("PATCH", &format!("/people/{cem_id}"), &cem, admin.clone()).await;
    refused(&myself, StatusCode::FORBIDDEN, "needs_admin");

    // The last admin stays one.
    let demoted = running.api("PATCH", &format!("/people/{ada_id}"), &ada, json!({"role": "member"})).await;
    refused(&demoted, StatusCode::CONFLICT, "last_admin");
    refused(
        &running.api("DELETE", &format!("/people/{ada_id}"), &ada, Value::Null).await,
        StatusCode::CONFLICT,
        "oneself",
    );

    // An admin of the library makes accounts, and links to them until somebody uses them – but is no administrator of
    // the accounts.
    assert_eq!(running.api("PATCH", &format!("/people/{bob_id}"), &ada, admin).await.0, StatusCode::NO_CONTENT);
    let new = json!({"name": "Dan", "address": "dan@one.example", "role": "member"});
    let (status, dan) = running.api("POST", "/people", &bob, new).await;
    assert_eq!(status, StatusCode::CREATED, "{dan}");
    assert!(dan["link"]["url"].as_str().unwrap().contains("/login/password#"), "{dan}");
    let link_to_dan = format!("/people/{}/link", running.account("dan@one.example").await);
    assert_eq!(running.api("POST", &link_to_dan, &bob, Value::Null).await.0, StatusCode::OK);
    running.password("dan@one.example").await;
    let link = running.api("POST", &link_to_dan, &bob, Value::Null).await;
    refused(&link, StatusCode::FORBIDDEN, "needs_accounts");
    let link = running.api("POST", &format!("/people/{ada_id}/link"), &bob, Value::Null).await;
    refused(&link, StatusCode::FORBIDDEN, "needs_accounts");
    let (status, link) = running.api("POST", &format!("/people/{cem_id}/link"), &ada, Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{link}");
    assert!(link["url"].as_str().unwrap().starts_with("https://music.example.org/login/password#"));

    // A role less, and the group of the staff follows.
    let member = json!({"role": "leader"});
    assert_eq!(running.api("PATCH", &format!("/people/{bob_id}"), &ada, member).await.0, StatusCode::NO_CONTENT);
    assert_eq!(staff(&running, &tenant).await, 1);

    // Whoever is taken out sees nothing any more, but keeps the account – and can come back.
    let gone = format!("/people/{cem_id}");
    assert_eq!(running.api("DELETE", &gone, &ada, Value::Null).await.0, StatusCode::NO_CONTENT);
    refused(&running.api("DELETE", &gone, &ada, Value::Null).await, StatusCode::NOT_FOUND, "unknown_person");
    refused(&running.api("GET", "/instruments", &cem, Value::Null).await, StatusCode::FORBIDDEN, "not_in_library");
    let back = json!({"name": "Cem", "address": "cem@mail.example", "role": "leader"});
    let (status, added) = running.api("POST", "/people", &ada, back).await;
    assert_eq!((status, &added["link"]), (StatusCode::CREATED, &Value::Null));
    running.server.stop().await.unwrap();
    place.remove().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn new_documents_are_shown_to_the_staff_alone() {
    let Some(place) = Place::new().await else { return };
    let running = place.server().await;
    let ada = running.with_library().await;
    let bob = running.person(&ada, "bob@one.example", "library").await;
    let cem = running.person(&ada, "cem@one.example", "member").await;
    let (_, spaces) = running.send("GET", "/aktujo/api/v1/spaces", &ada, Value::Null).await;
    let space = spaces[0]["id"].as_str().unwrap().to_owned();
    let settings = format!("/aktujo/api/v1/spaces/{space}/settings");
    let (status, settings) = running.send("GET", &settings, &ada, Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{settings}");
    assert_eq!(settings["audience"]["grants"].as_array().unwrap().len(), 1, "{settings}");
    assert_eq!(settings["audience"]["grants"][0]["to"], json!("group"), "{settings}");
    // There is the library, and nobody but an administrator founds a space beside it.
    for token in [&bob, &cem] {
        let another = running.send("POST", "/aktujo/api/v1/spaces", token, json!({"name": "Mine"})).await;
        assert_eq!(another.0, StatusCode::FORBIDDEN, "{}", another.1);
    }
    // aktujo's own interface holds the same border: a member is in the space, and adds nothing to it.
    let members = format!("/aktujo/api/v1/spaces/{space}/accounts");
    let new = json!({"address": "cem@one.example", "role": "admin"});
    for token in [&bob, &cem] {
        assert_eq!(running.send("POST", &members, token, new.clone()).await.0, StatusCode::FORBIDDEN);
    }
    running.server.stop().await.unwrap();
    place.remove().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_web_app_is_where_people_come_to() {
    let Some(place) = Place::new().await else { return };
    let running = place.server().await;
    let root = running.answer("GET", "/", "", Value::Null).await;
    assert_eq!(root.headers()[header::LOCATION], "/notenwart/");
    assert_eq!(running.answer("GET", "/notenwart/people", "", Value::Null).await.status(), StatusCode::OK);
    // One signs in to notenwart, not to kernoid.
    let page = running.answer("GET", "/login", "", Value::Null).await;
    let page = axum::body::to_bytes(page.into_body(), usize::MAX).await.unwrap();
    let page = String::from_utf8(page.to_vec()).unwrap();
    assert!(page.contains(r#"name="kernoid-brand" content="notenwart""#), "{page}");
    assert_eq!(running.answer("GET", "/login/brand/icon", "", Value::Null).await.status(), StatusCode::OK);
    let (_, description) = running.api("GET", "/openapi.json", "", Value::Null).await;
    assert_eq!(description["info"]["license"]["identifier"], json!("MIT"));
    running.server.stop().await.unwrap();
    place.remove().await;
}

/// Pupils are often minors: aktujo and kernoid, asked past notenwart, do not tell a member who else is there.
#[tokio::test(flavor = "multi_thread")]
async fn members_do_not_learn_who_else_is_there() {
    let Some(place) = Place::new().await else { return };
    let running = place.server().await;
    let ada = running.with_library().await;
    let lea = running.person(&ada, "lea@one.example", "leader").await;
    let cem = running.person(&ada, "cem@one.example", "member").await;
    let (_, spaces) = running.send("GET", "/aktujo/api/v1/spaces", &cem, Value::Null).await;
    let space = spaces[0]["id"].as_str().unwrap().to_owned();
    let get = async |path: &str, token: &str| running.send("GET", path, token, Value::Null).await;

    let inside = |space: &str, rest: &str| format!("/aktujo/api/v1/spaces/{space}/{rest}");
    for (token, may) in [(&ada, true), (&lea, true), (&cem, false)] {
        for rest in ["members", "groups", "export", "roles", "settings"] {
            let (status, answer) = get(&inside(&space, rest), token).await;
            assert_eq!(status, if may { StatusCode::OK } else { StatusCode::FORBIDDEN }, "{rest} {answer}");
        }
    }
    // However the space is written.
    let encoded = format!("%{:02x}{}", space.as_bytes()[0], &space[1..]);
    for other in [encoded, space.to_uppercase(), space.replace('-', ""), "x".into()] {
        assert_ne!(get(&inside(&other, "members"), &cem).await.0, StatusCode::OK, "{other}");
    }
    // Another space is not the library's business: whoever founded it sees who is in it.
    let (status, other) = running.send("POST", "/aktujo/api/v1/spaces", &ada, json!({"name": "Board"})).await;
    assert!(status.is_success(), "{other}");
    let (_, spaces) = get("/aktujo/api/v1/spaces", &ada).await;
    let other = spaces.as_array().unwrap().iter().find(|found| found["id"] != json!(space)).unwrap()["id"].clone();
    let other = other.as_str().unwrap();
    let new = json!({"address": "cem@one.example", "role": "user"});
    let (status, answer) = running.send("POST", &inside(other, "accounts"), &ada, new).await;
    assert!(status.is_success(), "{answer}");
    let (status, members) = get(&inside(other, "members"), &cem).await;
    assert_eq!(status, StatusCode::OK, "{members}");

    // Pictures: everyone their own, and only those notenwart shows the others to theirs. Lea leads no ensemble.
    let png = b"\x89PNG\r\n\x1a\n not much of a picture";
    for token in [&ada, &lea, &cem] {
        assert_eq!(running.put_bytes("/v1/account/avatar", token, png).await, StatusCode::NO_CONTENT);
    }
    let ids = [running.account("ada@one.example").await, running.account("cem@one.example").await];
    for (token, listed, seen) in [(&ada, 3, [true, true]), (&lea, 1, [false, false]), (&cem, 1, [false, true])] {
        let (status, list) = get("/v1/avatars", token).await;
        assert_eq!((status, list.as_array().unwrap().len()), (StatusCode::OK, listed), "{list}");
        for (id, seen) in ids.iter().zip(seen) {
            let (status, _) = get(&format!("/v1/avatars/{id}"), token).await;
            assert_eq!(status, if seen { StatusCode::OK } else { StatusCode::NOT_FOUND });
        }
    }
    let (_, own) = get("/v1/avatars", &cem).await;
    assert_eq!(own[0]["account"], json!(ids[1].to_string()));
    assert_eq!(get("/v1/avatars", "").await.0, StatusCode::UNAUTHORIZED);

    // Out of the library, they learn no more than before.
    let gone = format!("/people/{}", ids[1]);
    assert_eq!(running.api("DELETE", &gone, &ada, Value::Null).await.0, StatusCode::NO_CONTENT);
    assert_eq!(get("/v1/avatars", &cem).await.1.as_array().unwrap().len(), 1);
    assert_eq!(get(&inside(&space, "members"), &cem).await.0, StatusCode::FORBIDDEN);
    running.server.stop().await.unwrap();
    place.remove().await;
}

/// Who leads an ensemble sees in notenwart who is in it, by name, and nobody else with a picture; kernoid, asked past
/// notenwart, tells them no more. The staff sees everyone in the library.
#[tokio::test(flavor = "multi_thread")]
async fn pictures_are_of_those_notenwart_shows() {
    let Some(place) = Place::new().await else { return };
    let running = place.server().await;
    let ada = running.with_library().await;
    let png = b"\x89PNG\r\n\x1a\n not much of a picture";
    let mut tokens = BTreeMap::from([("ada", ada.clone())]);
    let roles = [("lib", "library"), ("lea", "leader"), ("max", "leader"), ("cem", "member"), ("dan", "member")];
    for (name, role) in roles {
        tokens.insert(name, running.person(&ada, &format!("{name}@one.example"), role).await);
    }
    let mut ids = BTreeMap::new();
    for (name, token) in &tokens {
        assert_eq!(running.put_bytes("/v1/account/avatar", token, png).await, StatusCode::NO_CONTENT);
        ids.insert(*name, running.account(&format!("{name}@one.example")).await.to_string());
    }
    // Lea leads the choir with Cem in it, and plays in the band, which Max leads, beside Dan.
    let choir = running.add("/ensembles", &ada, json!({"name": "Choir"})).await;
    let band = running.add("/ensembles", &ada, json!({"name": "Band"})).await;
    let seats = [
        (&choir, "lea", true),
        (&choir, "cem", false),
        (&band, "max", true),
        (&band, "lea", false),
        (&band, "dan", false),
    ];
    for (ensemble, name, leads) in seats {
        let seat = format!("/ensembles/{ensemble}/members/{}", ids[name]);
        let (status, answer) = running.api("PUT", &seat, &ada, json!({"leads": leads, "plays": []})).await;
        assert!(status.is_success(), "{answer}");
    }

    let shown = async |name: &str| {
        let (status, list) = running.send("GET", "/v1/avatars", &tokens[name], Value::Null).await;
        assert_eq!(status, StatusCode::OK, "{list}");
        let list = list.as_array().unwrap().clone();
        let listed = |id: &String| list.iter().find(|picture| picture["account"] == json!(id));
        let mut shown = Vec::new();
        for (other, id) in &ids {
            let (status, _) = running.send("GET", &format!("/v1/avatars/{id}"), &tokens[name], Value::Null).await;
            assert_eq!(status == StatusCode::OK, listed(id).is_some(), "{other} to {name}: listed as well as given");
            if let Some(picture) = listed(id) {
                let has_address = picture.to_string().contains("@one.example");
                shown.push(format!("{other}{}", if has_address { "@" } else { "" }));
            }
        }
        shown.join(" ")
    };
    // With an @ where the address is told, too.
    let mut all = BTreeMap::new();
    for name in tokens.keys() {
        all.insert(*name, shown(name).await);
    }
    let everyone = "ada@ cem@ dan@ lea@ lib@ max@";
    let wanted = [
        ("ada", everyone),
        ("cem", "cem@"),
        ("dan", "dan@"),
        ("lea", "cem lea@"),
        ("lib", everyone),
        ("max", "dan lea max@"),
    ];
    assert_eq!(all, wanted.map(|(name, shown)| (name, shown.to_owned())).into());

    // As notenwart's own pages have it.
    refused(&running.api("GET", "/people", &tokens["lea"], Value::Null).await, StatusCode::FORBIDDEN, "needs_staff");
    let (_, seen) = running.api("GET", &format!("/ensembles/{choir}"), &tokens["lea"], Value::Null).await;
    assert_eq!(seen["members"].as_array().unwrap().len(), 2, "{seen}");
    assert!(seen["members"].as_array().unwrap().iter().all(|member| member.get("address").is_none()), "{seen}");
    let (_, seen) = running.api("GET", &format!("/ensembles/{band}"), &tokens["lea"], Value::Null).await;
    assert_eq!(seen["members"].as_array().unwrap().len(), 1, "{seen}");

    // At once: who leaves the ensemble, and who leaves the library.
    let gone = format!("/ensembles/{choir}/members/{}", ids["cem"]);
    assert_eq!(running.api("DELETE", &gone, &ada, Value::Null).await.0, StatusCode::NO_CONTENT);
    assert_eq!(shown("lea").await, "lea@");
    let gone = format!("/people/{}", ids["dan"]);
    assert_eq!(running.api("DELETE", &gone, &ada, Value::Null).await.0, StatusCode::NO_CONTENT);
    assert_eq!(shown("lib").await, "ada@ cem@ lea@ lib@ max@");
    assert_eq!(shown("max").await, "lea max@");
    running.server.stop().await.unwrap();
    place.remove().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn people_are_changed_together_or_not_at_all() {
    let Some(place) = Place::new().await else { return };
    let running = place.server().await;
    let ada = running.with_library().await;
    let lib = running.person(&ada, "lib@one.example", "library").await;
    let lea = running.person(&ada, "lea@one.example", "leader").await;
    let mut ids = Vec::new();
    for name in ["cem", "dan"] {
        let address = format!("{name}@one.example");
        running.person(&ada, &address, "member").await;
        ids.push(running.account(&address).await);
    }
    let lea_id = running.account("lea@one.example").await;
    let ada_id = running.account("ada@one.example").await;
    let choir = running.add("/ensembles", &ada, json!({"name": "Choir"})).await;
    let (_, instruments) = running.api("GET", "/instruments", &ada, Value::Null).await;
    let tuba = instruments.as_array().unwrap().iter().find(|i| i["name"] == "Tuba").unwrap()["id"].clone();
    let change = async |token: &str, people: Value, change: Value| {
        running.api("POST", "/people/changes", token, json!({ "people": people, "change": change })).await
    };
    let people = async || {
        let (_, people) = running.api("GET", "/people", &ada, Value::Null).await;
        let of = |person: &Value| {
            let ensembles = person["ensembles"].as_array().unwrap().len();
            let name = person["address"].as_str().unwrap().split('@').next().unwrap().to_owned();
            (name, person["role"].as_str().unwrap().to_owned(), ensembles)
        };
        people.as_array().unwrap().iter().map(of).collect::<Vec<_>>()
    };
    let is = |name: &str, role: &str, ensembles: usize| (name.to_owned(), role.to_owned(), ensembles);

    // Into an ensemble, with an instrument: the staff may; again, it changes nothing but the instrument.
    let join = json!({"do": "join", "ensemble": choir, "instrument": tuba, "number": 1});
    for token in [&lib, &ada] {
        assert_eq!(change(token, json!(ids), join.clone()).await.0, StatusCode::NO_CONTENT);
    }
    let second = json!({"do": "join", "ensemble": choir, "instrument": tuba, "number": 2});
    assert_eq!(change(&lib, json!([ids[0]]), second).await.0, StatusCode::NO_CONTENT);
    let (_, detail) = running.api("GET", &format!("/ensembles/{choir}"), &lib, Value::Null).await;
    let plays = |n: usize| detail["members"][n]["plays"].as_array().unwrap().len();
    assert_eq!((detail["members"].as_array().unwrap().len(), plays(0), plays(1)), (2, 2, 1), "{detail}");

    // One who is not there, and nobody is changed.
    let stranger = json!([ids[0], "00000000-0000-4000-8000-000000000000"]);
    refused(&change(&ada, stranger, json!({"do": "remove"})).await, StatusCode::NOT_FOUND, "unknown_person");
    refused(&change(&ada, json!([ids[0], ada_id]), json!({"do": "remove"})).await, StatusCode::CONFLICT, "oneself");
    let all = json!([ids[0], ids[1], lea_id, ada_id]);
    let member = json!({"do": "role", "role": "member"});
    refused(&change(&ada, all, member.clone()).await, StatusCode::CONFLICT, "last_admin");
    refused(&change(&ada, json!([]), member.clone()).await, StatusCode::UNPROCESSABLE_ENTITY, "people");
    let nothing = json!({"do": "join", "ensemble": choir, "instrument": choir});
    refused(&change(&ada, json!(ids), nothing).await, StatusCode::UNPROCESSABLE_ENTITY, "no_such_instrument");
    let nowhere = json!({"do": "leave", "ensemble": tuba});
    refused(&change(&ada, json!(ids), nowhere).await, StatusCode::NOT_FOUND, "unknown_ensemble");
    // Roles and who is in the library are an admin's; a leader changes nobody here, not even in their own ensemble.
    for (token, wanted, code) in [
        (&lib, json!({"do": "remove"}), "needs_admin"),
        (&lib, member.clone(), "needs_admin"),
        (&lea, json!({"do": "leave", "ensemble": choir}), "needs_staff"),
    ] {
        refused(&change(token, json!(ids), wanted).await, StatusCode::FORBIDDEN, code);
    }
    let before = [is("ada", "admin", 0), is("cem", "member", 1), is("dan", "member", 1)];
    assert_eq!(people().await, [&before[..], &[is("lea", "leader", 0), is("lib", "library", 0)]].concat());

    // Roles, one's own among them: another admin stays.
    assert_eq!(change(&ada, json!(ids), json!({"do": "role", "role": "admin"})).await.0, StatusCode::NO_CONTENT);
    assert_eq!(change(&ada, json!([ids[0], ada_id]), member).await.0, StatusCode::NO_CONTENT);
    let dan = running.sign_in("dan@one.example").await;
    assert_eq!(change(&dan, json!([ada_id]), json!({"do": "role", "role": "admin"})).await.0, StatusCode::NO_CONTENT);
    assert_eq!(people().await[..3], [is("ada", "admin", 0), is("cem", "member", 1), is("dan", "admin", 1)]);

    let leave = json!({"do": "leave", "ensemble": choir});
    assert_eq!(change(&lib, json!([ids[0], lea_id]), leave).await.0, StatusCode::NO_CONTENT);
    assert_eq!(people().await[1], is("cem", "member", 0));
    assert_eq!(change(&ada, json!([ids[0], ids[1]]), json!({"do": "remove"})).await.0, StatusCode::NO_CONTENT);
    assert_eq!(people().await, [is("ada", "admin", 0), is("lea", "leader", 0), is("lib", "library", 0)]);
    let (_, detail) = running.api("GET", &format!("/ensembles/{choir}"), &lib, Value::Null).await;
    assert_eq!(detail["members"], json!([]));
    running.server.stop().await.unwrap();
    place.remove().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn logos_are_for_those_who_belong_there() {
    let Some(place) = Place::new().await else { return };
    let running = place.server().await;
    let ada = running.with_library().await;
    let lib = running.person(&ada, "lib@one.example", "library").await;
    let lea = running.person(&ada, "lea@one.example", "leader").await;
    let cem = running.person(&ada, "cem@one.example", "member").await;
    let dan = running.person(&ada, "dan@one.example", "member").await;
    running.organisation("Two", "two.example", "eve@two.example").await;
    let eve = running.sign_in("eve@two.example").await;
    let choir = running.add("/ensembles", &ada, json!({"name": "Choir"})).await;
    for (address, leads) in [("lea@one.example", true), ("cem@one.example", false)] {
        let path = format!("/ensembles/{choir}/members/{}", running.account(address).await);
        let put = running.api("PUT", &path, &ada, json!({"leads": leads, "plays": []})).await;
        assert_eq!(put.0, StatusCode::OK, "{}", put.1);
    }
    let (library, ensemble) = ("/library/logo".to_owned(), format!("/ensembles/{choir}/logo"));
    let at = |path: &str| format!("{}{path}", common::API);
    let png = b"\x89PNG\r\n\x1a\n one".as_slice();

    refused(&running.api("GET", &library, &cem, Value::Null).await, StatusCode::NOT_FOUND, "no_logo");
    for token in [&lib, &lea, &cem] {
        assert_eq!(running.put_bytes(&at(&library), token, png).await, StatusCode::FORBIDDEN);
    }
    assert_eq!(running.put_bytes(&at(&library), &ada, png).await, StatusCode::NO_CONTENT);
    assert_eq!(running.put_bytes(&at(&ensemble), &cem, png).await, StatusCode::FORBIDDEN);
    assert_eq!(running.put_bytes(&at(&ensemble), &dan, png).await, StatusCode::NOT_FOUND);
    let jpeg = [0xff, 0xd8, 0xff, 0xe0, 1];
    assert_eq!(running.put_bytes(&at(&ensemble), &lea, &jpeg).await, StatusCode::NO_CONTENT);
    // What a browser would run is no picture, nor is what is too large.
    let svg = b"<svg xmlns='http://www.w3.org/2000/svg'><script>alert(1)</script></svg>";
    assert_eq!(running.put_bytes(&at(&library), &ada, svg).await, StatusCode::UNPROCESSABLE_ENTITY);
    let large = [png, &vec![0; 1024 * 1024]].concat();
    assert_eq!(running.put_bytes(&at(&library), &ada, &large).await, StatusCode::PAYLOAD_TOO_LARGE);

    let (status, headers, bytes) = running.file(&library, &cem).await;
    assert_eq!((status, &bytes[..], &headers["content-type"]), (StatusCode::OK, png, &"image/png".parse().unwrap()));
    assert_eq!(headers["x-content-type-options"], "nosniff");
    let seen = [(&ada, 200), (&lib, 200), (&lea, 200), (&cem, 200), (&dan, 404), (&eve, 409)];
    for (token, status) in seen {
        assert_eq!(running.file(&ensemble, token).await.0.as_u16(), status);
    }
    assert_eq!(running.file(&library, &eve).await.0, StatusCode::CONFLICT);
    assert_eq!(running.file(&library, "").await.0, StatusCode::UNAUTHORIZED);

    // Another picture has another version; the ensemble's is not the library's.
    let (_, status) = running.api("GET", "/status", &cem, Value::Null).await;
    let first = status["library"]["logo"].clone();
    let (_, list) = running.api("GET", "/ensembles", &cem, Value::Null).await;
    assert!(first.is_string() && list[0]["logo"].is_string() && first != list[0]["logo"], "{status} {list}");
    assert_eq!(running.put_bytes(&at(&library), &ada, &jpeg).await, StatusCode::NO_CONTENT);
    let (_, status) = running.api("GET", "/status", &cem, Value::Null).await;
    assert_eq!(status["library"]["logo"], list[0]["logo"]);

    // A symbol on a colour, for whoever leads.
    let look = format!("/ensembles/{choir}/look");
    let trumpet = json!({"symbol": "🎺", "colour": "#1D2B45"});
    let (status, choir_now) = running.api("PUT", &look, &lea, trumpet.clone()).await;
    assert_eq!((status, &choir_now["symbol"]), (StatusCode::OK, &json!("🎺")), "{choir_now}");
    refused(&running.api("PUT", &look, &cem, trumpet).await, StatusCode::FORBIDDEN, "needs_leading");
    for wrong in [json!({"symbol": "Choir"}), json!({"colour": "red;background:url(//x)"})] {
        refused(&running.api("PUT", &look, &lea, wrong).await, StatusCode::UNPROCESSABLE_ENTITY, "look");
    }

    // Whoever leaves sees it no more; removed, it is gone for all.
    let gone = format!("/ensembles/{choir}/members/{}", running.account("cem@one.example").await);
    assert_eq!(running.api("DELETE", &gone, &ada, Value::Null).await.0, StatusCode::NO_CONTENT);
    assert_eq!(running.file(&ensemble, &cem).await.0, StatusCode::NOT_FOUND);
    assert_eq!(running.api("DELETE", &ensemble, &lea, Value::Null).await.0, StatusCode::NO_CONTENT);
    refused(&running.api("GET", &ensemble, &ada, Value::Null).await, StatusCode::NOT_FOUND, "no_logo");

    // The pictures people chose are shown to nobody else where the library says so.
    for token in [&ada, &lea, &cem] {
        assert_eq!(running.put_bytes("/v1/account/avatar", token, png).await, StatusCode::NO_CONTENT);
    }
    let pictures =
        async |token: &str| running.send("GET", "/v1/avatars", token, Value::Null).await.1.as_array().unwrap().len();
    assert_eq!((pictures(&ada).await, pictures(&lea).await, pictures(&cem).await), (3, 1, 1));
    let off = json!({"pictures": false});
    refused(&running.api("PATCH", "/library", &lib, off.clone()).await, StatusCode::FORBIDDEN, "needs_admin");
    assert_eq!(running.api("PATCH", "/library", &ada, off).await.0, StatusCode::NO_CONTENT);
    assert_eq!((pictures(&ada).await, pictures(&lea).await, pictures(&cem).await), (1, 1, 1));
    let cems = format!("/v1/avatars/{}", running.account("cem@one.example").await);
    assert_eq!(running.send("GET", &cems, &ada, Value::Null).await.0, StatusCode::NOT_FOUND);
    // That is about pictures: who is there, the staff still knows.
    let (_, spaces) = running.send("GET", "/aktujo/api/v1/spaces", &ada, Value::Null).await;
    let members = format!("/aktujo/api/v1/spaces/{}/members", spaces[0]["id"].as_str().unwrap());
    assert_eq!(running.send("GET", &members, &ada, Value::Null).await.0, StatusCode::OK);
    running.server.stop().await.unwrap();
    place.remove().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_loses_the_database_ends_with_an_error() {
    let Some(place) = Place::new().await else { return };
    let start = async |told: &CancellationToken| {
        let program = Program::new().in_process();
        notenwart::start_with(place.settings(), program, Reader::text_layer(), told.child_token()).await.unwrap()
    };
    // Told to stop, it ends in order.
    let told = CancellationToken::new();
    let (server, app) = start(&told).await;
    told.cancel();
    notenwart::serve(server, app, &told).await.unwrap();

    let told = CancellationToken::new();
    let (server, app) = start(&told).await;
    let taken = "UPDATE kernoid.aktujo_process SET holder = gen_random_uuid()";
    assert!(sqlx::query(taken).execute(&mut place.database().await).await.unwrap().rows_affected() > 0);
    let served = tokio::time::timeout(Duration::from_secs(60), notenwart::serve(server, app, &told));
    assert!(served.await.expect("it notices").is_err());
    place.remove().await;
}
