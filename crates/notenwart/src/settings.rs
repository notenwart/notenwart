// SPDX-License-Identifier: AGPL-3.0-or-later
//! The settings: aktujo's with kernoid's in them, and notenwart's own under `[notenwart]`.

use std::path::Path;

use aktujo_server::{Accounts, Settings};
use kernoid_runtime::{
    bail, ensure,
    error::{Context, Error, Result},
};
use notenwart_service::{Ai, AiSettings, Choices};
use serde::Deserialize;

/// The schema aktujo has its tables and kernoid's in unless the settings say otherwise, and the one they are in here.
const SCHEMAS: (&str, &str) = ("aktujo", "kernoid");
/// What the variables of the environment for notenwart's own settings begin with.
const PREFIX: &str = "NOTENWART__";
/// aktujo's variable for the address of the server.
const PUBLIC_URL: &str = "AKTUJO__PUBLIC_URL";
const MIB: usize = 1024 * 1024;
/// The largest PDF unless the settings say otherwise, in MiB: the scanned parts of a long work for a large orchestra. And
/// the largest file aktujo takes.
const LARGEST: (usize, usize) = (200, 256);

/// Settings a server can start with.
#[derive(Debug)]
pub struct Config {
    pub server: Settings,
    pub choices: Choices,
}

/// `[notenwart]`.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Own {
    /// In MiB.
    largest_upload: Option<usize>,
    ai: Option<AiSettings>,
}

impl Config {
    /// Reads the file, and the environment over it.
    pub fn load(path: &Path) -> Result<Self> {
        let of = || format!("the settings in {}", path.display());
        Self::read(&kernoid_runtime::text_of(Some(path)).with_context(of)?, std::env::vars().collect()).with_context(of)
    }

    /// Reads `toml` with the variables `env` over it.
    pub fn read(toml: &str, env: Vec<(String, String)>) -> Result<Self> {
        let mut all: toml::Table = toml.parse()?;
        let own = match all.remove("notenwart") {
            Some(toml::Value::Table(own)) => own.to_string(),
            Some(_) => bail!("notenwart is a section: [notenwart]"),
            None => String::new(),
        };
        let own: Own = kernoid_runtime::read(&own, env.clone(), PREFIX).context("[notenwart]")?;
        let largest = own.largest_upload.unwrap_or(LARGEST.0);
        ensure!((1..=LARGEST.1).contains(&largest), "notenwart.largest_upload: 1 to {} MiB", LARGEST.1);
        let ai = own.ai.map(Ai::new).transpose().map_err(|error| Error::msg(format!("notenwart.{error}")))?;
        let server = ready(Settings::read(&all.to_string(), env)?)?;
        let Accounts::Kernoid(kernoid) = &server.accounts else { bail!("the accounts are not the server's own") };
        let mail = kernoid.mail.notification_relay.is_some();
        Ok(Self { server, choices: Choices { largest_upload: largest * MIB, ai, mail } })
    }
}

/// The address of the server a file of settings is for, the environment over it. Nothing else in it is looked at: whoever only
/// wants to reach the server needs none of its secrets.
pub fn public_url(path: &Path) -> Result<String> {
    let of = || format!("the settings in {}", path.display());
    if let Ok(url) = std::env::var(PUBLIC_URL) {
        return Ok(url);
    }
    address(&kernoid_runtime::text_of(Some(path)).with_context(of)?).with_context(of)
}

fn address(toml: &str) -> Result<String> {
    let all: toml::Table = toml.parse()?;
    Ok(all.get("public_url").and_then(toml::Value::as_str).context("public_url is missing")?.to_owned())
}

/// aktujo's settings as notenwart runs with them.
fn ready(mut settings: Settings) -> Result<Settings> {
    let Accounts::Kernoid(config) = &mut settings.accounts else {
        bail!("notenwart keeps its accounts itself: [kernoid], not [provider]");
    };
    let schema = &mut config.database.schema;
    if schema.as_deref() == Some(SCHEMAS.0) {
        *schema = Some(SCHEMAS.1.into());
    }
    ensure!(schema.as_deref() != Some("notenwart"), "kernoid.database.schema: notenwart's own tables are in notenwart");
    Ok(settings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_address_is_found_without_the_rest() {
        assert_eq!(address(MINIMAL).unwrap(), "http://notenwart.localhost:18080");
        assert_eq!(address("[kernoid]").unwrap_err().to_string(), "public_url is missing");
    }

    const MINIMAL: &str = r#"
        public_url = "http://notenwart.localhost:18080"
        key_file = "/nowhere/key"
        [kernoid.http]
        listen = "127.0.0.1:18080"
        public_scheme = "http"
        public_port = 18080
        [kernoid.database]
        url = "postgres://a@localhost/a"
        [kernoid.blob]
        kind = "folder"
        path = "/nowhere/originals"
        [kernoid.encryption]
        main_key = "1111111111111111111111111111111111111111111111111111111111111111"
    "#;

    fn read(own: &str, env: &[(&str, &str)]) -> Result<Config> {
        let env = env.iter().map(|&(name, value)| (name.to_owned(), value.to_owned())).collect();
        // A path that is absolute on Windows, too.
        let minimal = if cfg!(windows) { MINIMAL.replace("/nowhere/", "C:/nowhere/") } else { MINIMAL.to_owned() };
        Config::read(&format!("{minimal}\n{own}"), env)
    }

    #[test]
    fn a_section_of_ones_own() {
        let config = read("", &[]).unwrap();
        assert_eq!((config.choices.largest_upload, config.choices.ai.is_some()), (200 * MIB, false));
        let ai = "[notenwart.ai]\nprovider = \"openai\"\nurl = \"http://localhost:11434/v1\"\nmodel = \"m\"";
        let config = read(&format!("[notenwart]\nlargest_upload = 20\n{ai}"), &[]).unwrap();
        assert_eq!((config.choices.largest_upload, config.choices.ai.is_some()), (20 * MIB, true));
        // The key need not be in the file.
        let env = [("NOTENWART__AI__KEY", "hidden"), ("NOTENWART__LARGEST_UPLOAD", "30")];
        let config = read("[notenwart.ai]\nprovider = \"anthropic\"", &env).unwrap();
        assert_eq!(config.choices.largest_upload, 30 * MIB);
        assert!(!format!("{config:?}").contains("hidden"));
    }

    #[test]
    fn what_is_wrong_is_said() {
        for (own, said) in [
            ("[notenwart]\nlargest_upload = 300", "largest_upload"),
            ("[notenwart]\nlargest_uplod = 3", "largest_uplod"),
            ("[notenwart.ai]\nprovider = \"anthropic\"", "notenwart.ai.key"),
            ("[notenwart.ai]\nprovider = \"openai\"", "notenwart.ai.model"),
            ("[other]\na = 1", "other"),
        ] {
            let error = format!("{:#}", read(own, &[]).unwrap_err());
            assert!(error.contains(said), "{error}");
        }
    }
}
