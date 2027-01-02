---
title: Home
nav_order: 1
permalink: /
---

<img src="{{ '/assets/notenwart-mark-on-light.svg' | relative_url }}" alt="" width="96" height="96">

# notenwart documentation

notenwart is a sheet music library that a choir, orchestra, band or music school runs itself. PDFs are uploaded, split into parts
and given to ensembles; everyone sees the parts they play – on a phone, a tablet or the music stand, also without a connection.
{: .fs-5 .fw-300 }

Works, parts and ensembles, programmes with a running order, markings of one's own and for everyone, recordings to practise with,
loans of printed parts, guest links for substitutes. All of it is in the one program, for every server – and for
one person [on their own computer]({{ '/guide/local/' | relative_url }}), without one.

[Handbuch auf Deutsch]({{ '/de/' | relative_url }}){: .btn } [Podręcznik po polsku]({{ '/pl/' | relative_url }}){: .btn } [User guide]({{ '/guide/' | relative_url }}){: .btn }

![My music: an ensemble with a programme and the parts of one member]({{ '/assets/screenshots/my-music-en.png' | relative_url }})

| Page | What it covers |
|---|---|
| [User guide]({{ '/guide/' | relative_url }}) | playing, leading an ensemble, looking after the library, administration |
| [Handbuch auf Deutsch]({{ '/de/' | relative_url }}) | dasselbe auf Deutsch |
| [Podręcznik po polsku]({{ '/pl/' | relative_url }}) | to samo po polsku |
| [Running a server]({{ '/operations/' | relative_url }}) | installing, HTTPS, updating, backup and restoring |
| [Configuration]({{ '/configuration/' | relative_url }}) | every setting |
| [API]({{ '/api/' | relative_url }}) | the HTTP API and its OpenAPI description |
| [Contributing]({{ '/contributing/' | relative_url }}) | build, test and the rules of the repository |
| [Design]({{ '/rfc/' | relative_url }}) | the decisions, one RFC each |
| [Changelog]({{ '/changelog/' | relative_url }}) | what changed in each version |

Source code: [notenwart/notenwart](https://github.com/notenwart/notenwart) (AGPL-3.0-or-later; the API description in
`api/` is MIT).

notenwart is software only. **Whoever runs a server is responsible for the rights to the sheet music** uploaded and
shared on it; notenwart offers neutral tools and enforces nothing.
