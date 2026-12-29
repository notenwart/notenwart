---
title: In the terminal
parent: User guide
nav_order: 6
permalink: /guide/terminal/
---

# In the terminal

`notenwart tui` shows the library in a terminal, for quick work on a server without a browser or from your own computer:

- **Overview**: who you are and, for admins, what the server can do, how much the library holds and the steps of setting it up
- **People**: search; admins add someone, change a role, make a new link to choose a password, and remove someone
- **Ensembles**: their members with what they play, and their works
- **Works**: search, details, files and parts – or, for a member, **My music** with their parts

It has the rights of your account, as the web app has: what you may not do is not offered. Music itself is not shown, and everything
else – uploading, splitting, programmes, loans – is in the web app.

## Starting it

```sh
notenwart tui --server https://music.example.org
```

The program is the same one that runs the server; it needs nothing but the address, so it works from any computer with macOS or
Linux. Beside the server, `--server` can be left out: the address is in the settings. In the container, which has to
reach its public address itself, or from an image elsewhere:

```sh
docker compose exec notenwart notenwart tui
docker run --rm -it ghcr.io/notenwart/notenwart:0.2.0 tui --server https://music.example.org
```

It asks for your email address and password and, if your account has one, for a code of your authenticator app or a recovery code.
The password and the code are not shown and not kept, and leaving signs you out. An account that has **only a passkey or single sign-on**
cannot sign in here: use the web app, or choose a password in your account first. If your second factor is a passkey, add an
authenticator app.

A password is sent over HTTPS only; `http://` works for a server on the same computer.

## Keys and mouse

The keys that do something are at the bottom. A click does what the key or the row under it does, a second click on a row opens it.

| Key | Does |
|---|---|
| `1` … `4`, Tab | goes to a part, and asks the server again |
| ↑ ↓, Page Up, Page Down, Home, End | moves in a list or a page |
| Enter, Esc | opens, goes back |
| `/` | searches |
| `n`, `r`, `l`, `d` | someone new, their role, a link to choose a password, remove from the library |
| `m` | gives the mouse back to the terminal, to select a link and copy it; once more takes it again |
| `q`, Ctrl+C | ends it |

Nobody is removed without a question with their name.

It speaks German or Polish if the terminal does (`LANG=de_DE.UTF-8`, `LANG=pl_PL.UTF-8`), otherwise English. `NO_COLOR=1` turns the colours off.
