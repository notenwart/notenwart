// SPDX-License-Identifier: AGPL-3.0-or-later
// Which of the two builds of what draws PDFs (scripts/build-wasm.sh) this browser can run.

/** The smallest module with an instruction on vectors: a function that answers `i8x16.popcnt(i8x16.splat(0))`. */
const VECTORS = new Uint8Array([
	0, 97, 115, 109, 1, 0, 0, 0, 1, 5, 1, 96, 0, 1, 123, 3, 2, 1, 0, 10, 10, 1, 8, 0, 65, 0, 253, 15, 253, 98, 11
]);

/** Whether the browser knows vectors of 128 bits. Firefox on 32-bit ARM does not. */
export const hasSimd = () => WebAssembly.validate(VECTORS);
