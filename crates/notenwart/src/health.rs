// SPDX-License-Identifier: AGPL-3.0-or-later
//! Whether the server on this machine works: what the container asks every half minute, as its image has no curl.

use std::{
    io::{Read, Write},
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream},
    time::Duration,
};

use aktujo_server::Accounts;
use kernoid_runtime::{
    bail, ensure,
    error::{Context, Result},
};

use crate::Config;

/// How long each step may take. The server gives its database and its storage less than that.
const PATIENCE: Duration = Duration::from_secs(8);

/// Asks the server with these settings whether it answers and reaches its database and the originals. If it has the
/// certificate itself, only whether it takes connections: this speaks no TLS.
pub fn check(config: &Config) -> Result<()> {
    let Accounts::Kernoid(kernoid) = &config.server.accounts else { bail!("the accounts are not the server's own") };
    let here = from_here(kernoid.http.listen);
    let mut server =
        TcpStream::connect_timeout(&here, PATIENCE).with_context(|| format!("nothing answers at {here}"))?;
    if kernoid.http.tls.is_some() || kernoid.http.acme.is_some() {
        return Ok(());
    }
    server.set_read_timeout(Some(PATIENCE))?;
    server.set_write_timeout(Some(PATIENCE))?;
    server.write_all(format!("GET /readyz HTTP/1.1\r\nHost: {here}\r\nConnection: close\r\n\r\n").as_bytes())?;
    let mut answer = Vec::new();
    server.take(64 * 1024).read_to_end(&mut answer).context("the server does not answer")?;
    let answer = String::from_utf8_lossy(&answer);
    let status = answer.split(' ').nth(1).unwrap_or_default();
    ensure!(status == "200", "the server is not ready: {}", answer.lines().last().unwrap_or_default());
    Ok(())
}

/// Where a server that listens there is reached on its own machine.
fn from_here(listen: SocketAddr) -> SocketAddr {
    let ip = match listen.ip() {
        IpAddr::V4(ip) if ip.is_unspecified() => Ipv4Addr::LOCALHOST.into(),
        IpAddr::V6(ip) if ip.is_unspecified() => Ipv6Addr::LOCALHOST.into(),
        ip => ip,
    };
    SocketAddr::new(ip, listen.port())
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;

    use super::*;

    /// What is said of a server that gives this answer.
    fn said(answer: &'static str) -> Result<()> {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        let toml = format!(
            "public_url = \"http://notenwart.localhost\"\nkey_file = \"/nowhere/key\"\n[kernoid.http]\nlisten = \
             \"127.0.0.1:{port}\"\npublic_scheme = \"http\"\n[kernoid.database]\nurl = \"postgres://a@localhost/a\"\n\
             [kernoid.blob]\nkind = \"folder\"\npath = \"{}/nowhere\"\n[kernoid.encryption]\nmain_key = \"{}\"",
            if cfg!(windows) { "C:" } else { "" },
            "1".repeat(64)
        );
        let config = Config::read(&toml, Vec::new()).unwrap();
        let answering = std::thread::spawn(move || {
            let (mut asked, _) = server.accept().unwrap();
            let mut request = [0; 1024];
            let read = asked.read(&mut request).unwrap();
            assert!(request[..read].starts_with(b"GET /readyz HTTP/1.1\r\n"));
            asked.write_all(answer.as_bytes()).unwrap();
        });
        let said = check(&config);
        answering.join().unwrap();
        said
    }

    #[test]
    fn a_server_is_ready_or_not() {
        said("HTTP/1.1 200 OK\r\n\r\n{}").unwrap();
        let error = said("HTTP/1.1 503 Service Unavailable\r\n\r\n{\"database\":\"down\"}").unwrap_err();
        assert!(error.to_string().contains("database"), "{error:#}");
        assert!(said("").is_err());
    }

    #[test]
    fn a_server_on_every_address_is_asked_on_this_machine() {
        assert_eq!(from_here("0.0.0.0:1".parse().unwrap()), "127.0.0.1:1".parse().unwrap());
        assert_eq!(from_here("[::]:1".parse().unwrap()), "[::1]:1".parse().unwrap());
        assert_eq!(from_here("10.0.0.7:1".parse().unwrap()), "10.0.0.7:1".parse().unwrap());
    }
}
