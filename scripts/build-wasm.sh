#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-or-later
# Builds what draws PDFs in the browser (crates/notenwart-wasm) into the web app, twice: web/src/lib/pdf.wasm.gz and
# pdf-plain.wasm.gz, git-ignored. `pnpm build` and `pnpm dev` need both. Takes the target wasm32-unknown-unknown, which
# rust-toolchain.toml names.
set -eu
cd "$(dirname "$0")/.."
built="${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/wasm/notenwart_wasm.wasm"
build() {
	# A bound to the memory: a file cannot take more.
	RUSTFLAGS="$2 -C link-arg=--max-memory=1073741824 -C strip=symbols" \
		cargo build --locked --profile wasm --target wasm32-unknown-unknown -p notenwart-wasm
	# Packed, since the server packs nothing: 1.9 MB instead of 4.6. The browser unpacks it (web/src/lib/pdf.ts).
	gzip -9nc "$built" > "web/src/lib/$1.wasm.gz"
	ls -l "web/src/lib/$1.wasm.gz"
}
# With vectors of 128 bits scans are drawn about three times as fast. Firefox has none on 32-bit ARM and refuses the whole
# module there: it gets the plain one (web/src/lib/simd.ts).
build pdf "-C target-feature=+simd128"
build pdf-plain ""
