---
title: On one computer
parent: User guide
nav_order: 7
permalink: /guide/local/
---

# On one computer

notenwart also runs without a server: as a library on your own computer, for you alone. There is no account and no sign-in, and
it needs no Docker, no PostgreSQL and no settings. Works, parts, ensembles, programmes, recordings, loans and markings are as on a
server. What takes other people is not there: adding people, guest links, notices.

## Starting

Each [release](https://github.com/notenwart/notenwart/releases/latest) has the program as a package: for Macs with Apple silicon
(`aarch64-apple-darwin`), for Windows (`x86_64-pc-windows-msvc`) and for Linux (`x86_64` and `aarch64`). Unpack it, open a terminal
in the folder, and start it:

```sh
./notenwart local
```

The packages are not signed by Apple or Microsoft yet, so a Mac and Windows warn of the program or refuse it the first time. Where it
comes from can be checked with GitHub's `gh`: `gh attestation verify <package> --repo notenwart/notenwart`. With
[Rust](https://rustup.rs) and CMake the program can also be built: `cargo install --locked notenwart`.

It shows a **link**. Open it in a browser of the same computer; it works once and within ten minutes, and *Enter* shows a new one.
Then give the library a name and the language of its instruments. *Ctrl+C* ends the program, and a new start brings a new link.

| Option | What |
|---|---|
| `--dir` | another folder for the library; each is a library of its own |
| `--port` | another port than 8049. Parts kept on the device and settings in the browser belong to the port |
| `--name` | your name in the library |
| `--key-file` | keeps the key in this file instead of the key store of the system, for instance on a Linux without one |

## Where the music is

In one folder on this computer, which the program names at the start. Everything in it is encrypted; the key is in the key store
of the system (the keychain on a Mac). Only this computer gets an answer, and there only a browser opened with the link.

**Without the key the folder cannot be opened**, by nobody. A copy of the folder alone is no backup: export the library.

When a newer notenwart has to change its tables, it first keeps a copy of them in the folder `copies`, encrypted as they are; the
newest three stay. If there is no room for that, it changes nothing and says so. The copies are for a mishap with an update and hold
neither PDFs nor recordings.

## Backup and moving

*Settings* → *Export the library* gives everything in one file that ends in `.notenwart`. Inside it is a ZIP, with the PDFs and
recordings as they are. **The file is not encrypted**: keep it where nobody else gets at it.

*Settings* → *Import a library* reads such a file in, in a new library on another computer as well as on the server of your
ensemble or school. On a server an admin does it. The library there must not have works or ensembles yet; its instruments are
replaced by those of the file. Before anything is changed you see how much is in the file. If the import breaks off, choose the
file again: what is there already is not sent a second time.

After that there are **two libraries, which know nothing of each other**. Go on with one. Both have to run the same version of
notenwart, or the import says so.

On the server, you are a member of the ensembles you were in, and loans to yourself are yours. Loans to others keep the name you
wrote. Then [add the people]({{ '/guide/admin/' | relative_url }}#people).
