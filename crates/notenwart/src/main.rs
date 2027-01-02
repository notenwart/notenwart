// SPDX-License-Identifier: AGPL-3.0-or-later
//! The command line of notenwart.

use std::{path::PathBuf, process::ExitCode};

use aktujo_server::First;
use kernoid_runtime::{
    cli,
    error::{Context, Result},
};
use notenwart::Config;

/// The licences of what others made and is in the program (`scripts/licenses.py`); the web app brings its own.
const LICENSES: &str = include_str!("../licenses.txt");

kernoid_runtime::commands! {
    /// Sheet music for choirs, orchestras and bands: a self-hosted library.
    struct Cli {
        #[arg(command)]
        command: Command,
    }
}

kernoid_runtime::commands! {
    enum Command {
        /// Runs the server; makes or updates its tables first.
        Serve {
            /// The file of settings.
            #[arg(long, env = "NOTENWART_CONFIG", default = "notenwart.toml")]
            config: PathBuf,
        },
        /// Runs a library on this computer, for one person: without a server, a database, settings or an account. Shows the
        /// link that opens it.
        Local {
            /// The folder of the library, made if it is not there; without it, `notenwart` where programs keep their data.
            #[arg(long)]
            dir: Option<PathBuf>,
            /// The port on this computer; 8049 unless told otherwise.
            #[arg(long)]
            port: Option<u16>,
            /// Keeps the key of the library in this file instead of in the key store of the system. Who has it and the folder
            /// can read everything: keep them apart.
            #[arg(long)]
            key_file: Option<PathBuf>,
            /// Your name, in the library; without it, the one you have on this computer.
            #[arg(long)]
            name: Option<String>,
            /// For an app that starts the program: it says what it needs on the standard input and reads JSON.
            #[arg(long)]
            app: bool,
        },
        /// Sets up an empty server – its first organisation and an administrator – and shows the link where they choose
        /// a password. Run again, it changes nothing.
        SetUp {
            /// The file of settings.
            #[arg(long, env = "NOTENWART_CONFIG", default = "notenwart.toml")]
            config: PathBuf,
            /// The name of the organisation.
            #[arg(long)]
            organisation: String,
            /// The administrator's address; its domain becomes the organisation's.
            #[arg(long)]
            administrator: String,
            /// The administrator's name; without it, the part of the address before the @.
            #[arg(long)]
            name: Option<String>,
        },
        /// Asks the running server whether it works, for the container: fails if it does not.
        Healthcheck {
            /// The file of settings.
            #[arg(long, env = "NOTENWART_CONFIG", default = "notenwart.toml")]
            config: PathBuf,
        },
        /// Shows the library in the terminal: people, ensembles, works, and the steps of setting it up. One signs in as in
        /// the web app, to a server on this computer or another one.
        Tui {
            /// The address of the server, as https://music.example.org; without it, the one in the file of settings.
            #[arg(long)]
            server: Option<String>,
            /// The file of settings.
            #[arg(long, env = "NOTENWART_CONFIG", default = "notenwart.toml")]
            config: PathBuf,
        },
        /// Prints the description of the API (OpenAPI).
        Openapi,
        /// Prints the licences of what others made and is in the program and its web app.
        Licenses,
    }
}

fn main() -> ExitCode {
    // First: PDFs are read and drawn in processes of their own, which are this program started again.
    aktujo_service::work_apart();
    let cli: Cli = cli::parse("notenwart", env!("CARGO_PKG_VERSION"));
    match run(cli.command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("notenwart: {error:#}");
            ExitCode::FAILURE
        }
    }
}

/// The licences of the program and of the web app in it.
fn licenses() -> String {
    // Without a build of web/ there is nothing of it in the program either.
    notenwart_web::licenses().map_or(LICENSES.to_owned(), |web| format!("{LICENSES}{}\n{web}", "-".repeat(80)))
}

#[tokio::main]
async fn run(command: Command) -> Result<()> {
    match command {
        Command::Serve { config } => notenwart::run(Config::load(&config)?).await,
        Command::Local { dir, port, key_file, name, app } => {
            let options = notenwart::local::Options { folder: dir, port, key_file, name, app };
            Ok(notenwart::local::run(options).await?)
        }
        Command::SetUp { config, organisation, administrator, name } => {
            let settings = Config::load(&config)?.server;
            let made = notenwart::set_up(&settings, First { organisation, administrator, name }).await?;
            match made.link {
                Some(link) => println!("Choose the administrator's password here, once, within a day:\n{link}"),
                None => println!("The server is set up already; nothing was changed."),
            }
            Ok(())
        }
        Command::Healthcheck { config } => notenwart::check(&Config::load(&config)?),
        Command::Tui { server, config } => {
            let server = match server {
                Some(server) => server,
                None => {
                    notenwart::public_url(&config).context("say which server: --server https://music.example.org")?
                }
            };
            Ok(notenwart_tui::run(&server).await?)
        }
        Command::Openapi => {
            print!("{}", notenwart_api::openapi());
            Ok(())
        }
        Command::Licenses => {
            cli::print_text(&licenses());
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::licenses;

    #[test]
    fn it_brings_the_licences_of_what_is_in_it() {
        let all = licenses();
        let has = |name: &str| all.lines().any(|line| line == name);
        for name in ["Rust's standard library", "pdf.js (in hayro)", "tokio", "tract-core"] {
            assert!(has(name), "{name}");
        }
        assert_eq!(has("svelte"), notenwart_web::licenses().is_some());
    }
}
