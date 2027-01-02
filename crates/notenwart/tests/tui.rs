// SPDX-License-Identifier: AGPL-3.0-or-later
//! The terminal interface as a client of a server that listens, as on another computer – all but the terminal itself. All
//! names are made up.

mod common;

use axum::{Router, http::StatusCode};
use common::{PASSWORD, Place};
use kernoid_crypt::otp::Totp;
use notenwart_tui::{Client, Console, Failure, Input, Next, Outcome, Page, Request, Role, Session, Texts, Theme, draw};
use ratatui::{
    Terminal,
    backend::TestBackend,
    crossterm::event::{KeyCode, KeyModifiers, MouseButton, MouseEvent, MouseEventKind},
};
use serde_json::{Value, json};
use tokio::net::TcpListener;

/// Someone at their terminal, signed in.
struct Desk {
    console: Console,
    session: Session,
}

impl Desk {
    async fn sit_down(client: &Client, address: &str) -> Desk {
        let (session, next) = client.sign_in(address, PASSWORD).await.unwrap();
        assert_eq!(next, Next::Nothing);
        let (console, first) = Console::new(Texts::English, Theme::NoColor);
        let mut desk = Desk { console, session };
        desk.ask(Some(first)).await;
        desk
    }

    /// Carries out what the console asks for, as the program does.
    async fn ask(&mut self, mut request: Option<Request>) {
        while let Some(one) = request {
            request = self.console.outcome(self.session.carry_out(one).await.unwrap());
        }
    }

    async fn press(&mut self, key: KeyCode) {
        let request = self.console.key(key.into());
        self.ask(request).await;
    }

    async fn write(&mut self, text: &str) {
        for c in text.chars() {
            self.press(KeyCode::Char(c)).await;
        }
    }

    fn rows(&mut self) -> Vec<String> {
        let mut terminal = Terminal::new(TestBackend::new(110, 30)).unwrap();
        terminal.draw(|frame| draw(frame, &mut self.console)).unwrap();
        let buffer = terminal.backend().buffer();
        (0..30).map(|y| (0..110).map(|x| buffer[(x, y)].symbol()).collect::<String>()).collect()
    }

    /// Fails unless `text` is on the screen.
    fn sees(&mut self, text: &str) {
        let rows = self.rows().join("\n");
        assert!(rows.contains(text), "no {text:?} in\n{rows}");
    }

    async fn click(&mut self, text: &str) {
        let rows = self.rows();
        let at = rows.iter().enumerate().find_map(|(y, row)| row.find(text).map(|x| (row[..x].chars().count(), y)));
        let (x, y) = at.unwrap_or_else(|| panic!("no {text:?} in\n{}", rows.join("\n")));
        let kind = MouseEventKind::Down(MouseButton::Left);
        let click = MouseEvent { kind, column: x as u16, row: y as u16, modifiers: KeyModifiers::NONE };
        let request = self.console.mouse(click);
        self.ask(request).await;
    }
}

fn said(failure: Failure) -> String {
    match failure {
        Failure::Other(text) => text,
        other => panic!("{other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn people_ensembles_and_works_from_another_computer() {
    let Some(place) = Place::new().await else { return };
    // A port nobody has, for the server later.
    let port = TcpListener::bind("127.0.0.1:0").await.unwrap().local_addr().unwrap().port();
    let running = place.server_with(|| place.settings_on(port)).await;
    let ada = running.with_library().await;
    running.person(&ada, "lib@one.example", "library").await;
    running.person(&ada, "bo@one.example", "member").await;
    let band = running.add("/ensembles", &ada, json!({"name": "Band\u{202e}"})).await;
    let work = running.add("/works", &ada, json!({"title": "Marsch der Muster", "composer": "Anna Erfunden"})).await;
    let member = format!("/ensembles/{band}/members/{}", running.account("bo@one.example").await);
    assert!(running.api("PUT", &member, &ada, json!({})).await.0.is_success());
    let works = format!("/ensembles/{band}/works");
    assert!(running.api("POST", &works, &ada, json!({"works": [work]})).await.0.is_success());

    let client = Client::new(&format!("http://music.localhost:{port}/notenwart/"), Texts::English).unwrap();
    assert!(said(client.check().await.unwrap_err()).contains("does not answer"), "nobody listens yet");
    let served = tokio::spawn(running.server.serve_app(running.client.app));
    common::until("listening", async || client.check().await.is_ok()).await;

    let wrong = client.sign_in("ada@one.example", "not the password").await.unwrap_err();
    assert!(said(wrong).starts_with("The address or the password is wrong."));

    // An admin, with the keyboard.
    let mut admin = Desk::sit_down(&client, "ada@one.example").await;
    admin.sees("Signed in as     Ada (ada@one.example)");
    admin.sees("People: 3 · Ensembles: 1 · Works: 1");
    admin.press(KeyCode::Char('2')).await;
    admin.press(KeyCode::Char('n')).await;
    admin.write("Mia Muster").await;
    admin.press(KeyCode::Tab).await;
    admin.write("mia").await;
    admin.press(KeyCode::Enter).await;
    admin.sees("New person – This is not an email address.");
    admin.write("@one.example").await;
    admin.press(KeyCode::Enter).await;
    let Some(Page::Link { name, link }) = admin.console.page.clone() else { panic!("{:?}", admin.console) };
    assert!(name == "Mia Muster" && link.url.starts_with(&format!("http://music.localhost:{port}/")), "{link:?}");
    admin.press(KeyCode::Esc).await;
    admin.press(KeyCode::Char('/')).await;
    admin.write("mia").await;
    admin.press(KeyCode::Enter).await;
    admin.press(KeyCode::Char('r')).await;
    admin.press(KeyCode::Right).await;
    admin.press(KeyCode::Enter).await;
    admin.sees("Mia Muster has the role Leader now.");
    assert_eq!(admin.console.shown_people()[0].role, Role::Leader);

    // And with the mouse.
    admin.click("l link").await;
    let Some(Page::Link { link: again, .. }) = admin.console.page.clone() else { panic!("{:?}", admin.console) };
    assert_ne!(again.url, link.url);
    admin.click("esc back").await;
    admin.click("d remove").await;
    admin.sees("Remove Mia Muster from the library?");
    admin.click("y remove").await;
    admin.sees("Mia Muster is not in the library any more.");
    admin.sees("No matches");
    let people = admin.session.carry_out(Request::People).await.unwrap();
    assert!(matches!(people, Outcome::People(people) if people.len() == 3));

    // The only admin stays one, and what was refused changes nothing.
    admin.press(KeyCode::Char('/')).await;
    admin.press(KeyCode::Esc).await;
    let at = admin.console.shown_people().iter().position(|person| person.name == "Ada").unwrap();
    admin.press(KeyCode::Home).await;
    for _ in 0..at {
        admin.press(KeyCode::Down).await;
    }
    admin.press(KeyCode::Char('r')).await;
    assert!(matches!(&admin.console.input, Some(Input::ChooseRole { role: Role::Admin, .. })));
    admin.press(KeyCode::Right).await;
    admin.press(KeyCode::Enter).await;
    admin.sees("The library needs an admin: give someone else the role first.");
    assert_eq!(admin.console.role(), Some(Role::Admin));

    // What comes from people does not steer the terminal.
    admin.click("3 Ensembles").await;
    admin.sees("Band�");
    admin.press(KeyCode::Enter).await;
    admin.sees("bo@one.example");
    admin.sees("Marsch der Muster – Anna Erfunden");
    admin.press(KeyCode::Char('4')).await;
    admin.press(KeyCode::Char('/')).await;
    admin.write("no & such").await;
    admin.press(KeyCode::Enter).await;
    admin.sees("No matches");
    admin.press(KeyCode::Char('/')).await;
    admin.press(KeyCode::Esc).await;
    admin.press(KeyCode::Enter).await;
    admin.sees("Composer: Anna Erfunden");

    // The library staff sees everyone and changes nobody: neither is it offered, nor does the server do it.
    let mut staff = Desk::sit_down(&client, "lib@one.example").await;
    staff.press(KeyCode::Char('2')).await;
    staff.sees("bo@one.example");
    assert!(!staff.rows().join("\n").contains("n new"));
    let new = Request::AddPerson { name: "Eve".into(), address: "eve@one.example".into(), role: Role::Admin };
    let (text, rights) = ("Only admins may do this.".to_owned(), true);
    assert_eq!(staff.session.carry_out(new).await, Ok(Outcome::Failed { text, rights }));

    // A member: their ensembles and their music.
    let mut member = Desk::sit_down(&client, "bo@one.example").await;
    member.sees("2 Ensembles   3 My music");
    member.press(KeyCode::Char('3')).await;
    assert!(member.console.message.is_none(), "{:?}", member.console.message);
    member.press(KeyCode::Char('2')).await;
    member.press(KeyCode::Enter).await;
    member.sees("Marsch der Muster");
    let refused = member.session.carry_out(Request::People).await.unwrap();
    assert!(matches!(refused, Outcome::Failed { rights: true, .. }), "{refused:?}");

    // Signed out, the session is over at the server too.
    for desk in [&admin, &staff, &member] {
        desk.session.sign_out().await.unwrap();
        assert_eq!(desk.session.carry_out(Request::Overview).await, Err(Failure::SignedOut));
        assert_eq!(desk.session.sign_out().await, Ok(()), "twice is no failure");
    }
    // Ended as the program ends. Aborted, its connections go only with the runtime, for which aktujo's thread that
    // synchronises waited for ever before aktujo 0.11.
    running.shutdown.cancel();
    served.await.unwrap().unwrap();
    place.remove().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_second_factor_is_asked_for() {
    let Some(place) = Place::new().await else { return };
    let port = TcpListener::bind("127.0.0.1:0").await.unwrap().local_addr().unwrap().port();
    let running = place.server_with(|| place.settings_on(port)).await;
    let ada = running.with_library().await;
    let (status, setup) = running.send("POST", "/v1/account/totp", &ada, Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{setup}");
    let secret = kernoid_codec::base32::STANDARD_NO_PAD.decode(setup["secret"].as_str().unwrap()).unwrap();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    let code = |step| json!({"code": Totp::DEFAULT.code(&secret, step)});
    let step = Totp::DEFAULT.step_at(now);
    let (status, _) = running.send("POST", "/v1/account/totp/confirm", &ada, code(step)).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let served = tokio::spawn(running.server.serve_app(running.client.app));

    let client = Client::new(&format!("http://music.localhost:{port}"), Texts::German).unwrap();
    common::until("listening", async || client.check().await.is_ok()).await;
    let (session, next) = client.sign_in("ada@one.example", PASSWORD).await.unwrap();
    assert_eq!(next, Next::Code);
    assert_eq!(session.carry_out(Request::Overview).await, Err(Failure::SignedOut), "not yet");
    for wrong in ["000000", "no such code"] {
        assert_eq!(said(session.code(wrong).await.unwrap_err()), "Dieser Code ist falsch.");
    }
    // A code works once, so it is the next one.
    session.code(code(step + 1)["code"].as_str().unwrap()).await.unwrap();
    assert!(matches!(session.carry_out(Request::Overview).await, Ok(Outcome::Overview(_))));
    session.sign_out().await.unwrap();
    running.shutdown.cancel();
    served.await.unwrap().unwrap();
    place.remove().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_is_no_notenwart() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let app = Router::new().route("/notenwart/api/v1/status", axum::routing::get(|| async { "<h1>Hello</h1>" }));
    tokio::spawn(async move { axum::serve(listener, app).await });
    let client = Client::new(&format!("http://127.0.0.1:{port}"), Texts::English).unwrap();
    assert!(said(client.check().await.unwrap_err()).contains("there is no notenwart"));
    let sign_in = client.sign_in("ada@one.example", PASSWORD).await.unwrap_err();
    assert!(said(sign_in).contains("there is no notenwart"));
    // Nor is a password ever sent unencrypted over a network.
    assert!(said(Client::new("http://music.example.org", Texts::English).unwrap_err()).contains("https://"));
}
