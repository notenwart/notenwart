# SPDX-License-Identifier: AGPL-3.0-or-later
# The image of a server: `notenwart serve` with the settings in /etc/notenwart/server.toml, and everything in the one program –
# the web app, kernoid, aktujo and its models for reading scans, too. image.yml builds it for each architecture on a machine
# of its own. How to run it: deploy/compose.yaml, docs/operations.md. Images from outside are pinned by digest.

# What draws PDFs in the browser. The rest of the workspace is there because Cargo wants every member.
FROM docker.io/library/rust:1.99.1-slim-trixie@sha256:f6c4a35d21dbb3c89d7a8d056c193e94fc09037f2b58dd858b09c39a47dd02d7 AS wasm
WORKDIR /src
# The target for the browser, which rust-toolchain.toml names, is fetched here once, not by each step again.
COPY rust-toolchain.toml ./
RUN rustup toolchain install
COPY Cargo.toml Cargo.lock ./
COPY crates crates
COPY scripts/build-wasm.sh scripts/
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    mkdir -p web/src/lib && scripts/build-wasm.sh

# The web app. Install scripts of dependencies do not run.
FROM docker.io/library/node:26.11.1-trixie-slim@sha256:193fe51b64e77981119c98c2002c9e32a70e2f006fb4d25068ce0558998917f0 AS web
RUN npm install --global --ignore-scripts --no-audit --no-fund pnpm@12.13.0
WORKDIR /src/web
COPY web/package.json web/pnpm-lock.yaml web/pnpm-workspace.yaml ./
RUN pnpm install --frozen-lockfile
COPY web/ ./
COPY --from=wasm /src/web/src/lib/pdf*.wasm.gz src/lib/
RUN pnpm build

# CMake builds a dependency in C, Perl configures OpenSSL (vendored, for SQLCipher).
FROM docker.io/library/rust:1.99.1-slim-trixie@sha256:f6c4a35d21dbb3c89d7a8d056c193e94fc09037f2b58dd858b09c39a47dd02d7 AS build
# hadolint ignore=DL3008
RUN apt-get update && apt-get install -y --no-install-recommends cmake make perl && rm -rf /var/lib/apt/lists/*
WORKDIR /src
COPY rust-toolchain.toml ./
RUN rustup toolchain install
COPY . .
COPY --from=web /src/crates/notenwart-web/web crates/notenwart-web/web
# The queries are checked against crates/notenwart-store/.sqlx, not a live database.
ENV SQLX_OFFLINE=true
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p notenwart && cp target/release/notenwart /notenwart
# Where a server keeps the originals and, apart from them, aktujo's key: a new volume takes the owner of the folder it is
# mounted on.
RUN mkdir /data /key

# Debian's C library, the certificates of the authorities and a user without rights (65532), no shell. distroless publishes
# no version tags; the digest pins the image of 2026-10-23.
FROM gcr.io/distroless/cc-debian13:nonroot@sha256:83b9b50586253821cf63ffcec87d3d94265a093ad30da232039af962dd8f4edf
LABEL org.opencontainers.image.title="notenwart" \
      org.opencontainers.image.description="Self-hosted sheet music library for choirs, orchestras, bands and music schools" \
      org.opencontainers.image.source="https://github.com/notenwart/notenwart" \
      org.opencontainers.image.documentation="https://notenwart.dev/operations/" \
      org.opencontainers.image.licenses="AGPL-3.0-or-later"
COPY --from=build /notenwart /usr/local/bin/notenwart
COPY --from=build --chown=65532:65532 --chmod=700 /data /var/lib/notenwart
COPY --from=build --chown=65532:65532 --chmod=700 /key /var/lib/notenwart-key
# The licences of what others made and is in the program and its web app; the packages of the base bring their own
# (/usr/share/doc).
COPY LICENSE crates/notenwart/licenses.txt /usr/share/doc/notenwart/
COPY web/public/licenses.txt /usr/share/doc/notenwart/web-app-licenses.txt
USER 65532:65532
EXPOSE 18080
ENV NOTENWART_CONFIG=/etc/notenwart/server.toml
# Whether the server answers and reaches its database and the originals. After a crash it may wait a minute for the database.
HEALTHCHECK --interval=30s --timeout=10s --start-period=120s --start-interval=2s CMD ["/usr/local/bin/notenwart", "healthcheck"]
ENTRYPOINT ["/usr/local/bin/notenwart"]
CMD ["serve"]
