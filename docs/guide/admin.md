---
title: Administration
parent: User guide
nav_order: 5
permalink: /guide/admin/
---

# Administration

Admins set the library up, add people and give them their roles. How a server is installed is in
[Running a server]({{ '/operations/' | relative_url }}).

## The first start

The operator of the server gives the first administrator a link to choose a password. Whoever signs in then finds *Set up the
library*: its name, and the language of the built-in instruments. They are its first admin.

## Setting up

*System*, for admins, lists the steps and which are done; *My music* reminds admins of what is open.

1. **Logo** (optional) – under *Settings*. It is at the top of every page.
2. **Check the instruments** – see [Instruments]({{ '/guide/library/' | relative_url }}#instruments); tick it off yourself.
3. **Create the ensembles** – choirs, orchestras, classes, courses.
4. **Add people** – see below.
5. **Bring in the music** – see [Importing a folder]({{ '/guide/library/' | relative_url }}#importing-a-folder).
6. **Email** – for notices by mail; the operator sets it up at the server.
7. **Try a notice** – sends one to yourself.
8. **Back up regularly** – the operator does; tick it off once it runs *and* a backup has been restored for a try.

Below that, *This server* says the version, whether mail is sent, how large a file may be, and what is in the library.

![The page System with the steps of setting up]({{ '/assets/screenshots/system-en.png' | relative_url }})

**A library from one computer:** whoever began with notenwart on their [own computer]({{ '/guide/local/' | relative_url }}) gives you its
file; *Settings* → *Import a library* reads it in, as long as there are no works and ensembles here.

**Pictures of people:** under *Settings* you decide whether leaders and the library staff see the pictures people chose for
their accounts. Think about it if many are minors.

## People

*People* lists everyone in the library with their role and ensembles.

**One person:** name, email, role, *Add*. If there is no account for the address yet, one is made, and you get a link with which
the person chooses a password. Give it to them only: whoever has it has the account. It works once and for a day; the link
symbol in the row makes a new one. notenwart sends no mail for this.

**Many at once:** *Import from a table* takes a CSV file from Excel, LibreOffice or Numbers with the columns Name and Email and,
if you like, Role, Ensemble, Instrument and Part, in English, German or Polish; *Download a template* has them. One row for each person
and ensemble, at most 2000. Every row is checked first, and nothing is imported unless all are right. Ensembles that are not
there are made. The links come as a file – only then, so save it.

**Several in the table:** tick them to add them to an ensemble, with an instrument, or take them out of one, to change their
role, to make new links, or to remove them.

**Roles** are explained in the [overview]({{ '/guide/' | relative_url }}). Nobody takes their own admin role away or
removes themselves: the library always has an admin.

**After a school year:** *Select members without an ensemble* ticks those who left, to look at and remove.

## Accounts

Whoever is taken out of the library leaves its ensembles, but keeps the account: that belongs to the organisation.
**Administrators of the organisation** manage accounts at `/app/` – the first administrator is one. They

- make a new link for somebody who has forgotten their password,
- deactivate and delete accounts,
- answer requests about personal data.

An admin of the library who is no administrator makes accounts for new people, and new links for those who have not signed in
yet; nothing else.

## Personal data

- Everyone gets a copy of their data, or asks for its deletion, in their account under *Privacy*. For somebody else an
  administrator of the organisation does it. Both links are on the page *System*.
- A request to delete an account is refused while the person has printed parts on loan or is the library's only admin. An
  administrator who deletes a deactivated account is **not** stopped by that – look first.
- notenwart stores names, email addresses, roles, ensembles, instruments, loans and what people write on their parts. There
  is no tracking and no telemetry.

Whoever runs a server is responsible for the data on it, and for the rights to the sheet music that is shared there.
