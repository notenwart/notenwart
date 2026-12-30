// SPDX-License-Identifier: AGPL-3.0-or-later
// The web app is built into the crate notenwart-web, which has it in the binary, and is at /notenwart/ there. In
// development `pnpm dev` serves it and passes everything else on to a `notenwart serve` – where NOTENWART_SERVER says, or
// at http://127.0.0.1:18080 –, so that signing in works too: open http://notenwart.localhost:5173/notenwart/, as the
// server knows itself by its name.
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { createHash } from 'node:crypto';
import { readdirSync, readFileSync } from 'node:fs';
import { defineConfig, type Plugin } from 'vite';

const target = process.env.NOTENWART_SERVER ?? 'http://127.0.0.1:18080';

/** Tells the service worker which files the app has, and by their contents which version it is. */
function shell(): Plugin {
	return {
		name: 'notenwart-shell',
		apply: 'build',
		generateBundle(_, bundle) {
			const hash = createHash('sha256');
			const files: string[] = [];
			const add = (name: string, content: string | Uint8Array) => {
				hash.update(name).update(content);
				if (!APART.has(name) && !name.endsWith('.map')) files.push(name);
			};
			for (const [name, built] of Object.entries(bundle)) add(name, built.type === 'chunk' ? built.code : built.source);
			for (const name of readdirSync('public')) add(name, readFileSync(`public/${name}`));
			// By these names the service worker leaves out the one the browser does not run.
			for (const drawer of ['assets/pdf.wasm-', 'assets/pdf-plain.wasm-'])
				if (!files.some((file) => file.startsWith(drawer))) this.error(`no ${drawer}`);
			const worker = bundle[WORKER];
			if (worker?.type !== 'chunk' || !LIST.test(worker.code)) this.error('no service worker');
			const listed = JSON.stringify({ version: hash.digest('hex').slice(0, 16), files: files.sort() });
			worker.code = worker.code.replace(LIST, () => JSON.stringify(listed));
		}
	};
}

const WORKER = 'service-worker.js';
/** What is not kept on the device: the page is kept by its address, the rest nobody needs to play. */
const APART = new Set(['index.html', WORKER, 'licenses.txt']);
/** Where the list goes in it. */
const LIST = /(['"`])%SHELL%\1/;

export default defineConfig({
	base: '/notenwart/',
	plugins: [svelte(), shell()],
	worker: { format: 'iife' },
	build: {
		outDir: '../crates/notenwart-web/web',
		emptyOutDir: true,
		assetsInlineLimit: 0,
		// They say whose code is in the app (scripts/licenses.py).
		sourcemap: true,
		rolldownOptions: {
			input: { index: 'index.html', 'service-worker': 'src/service-worker.ts' },
			output: {
				// The service worker is asked for by name, and whatever it is responsible for is below its address.
				entryFileNames: ({ name }) => (name === 'service-worker' ? WORKER : 'assets/[name]-[hash].js')
			}
		}
	},
	// The browser's Host header is passed on as it is: the server refuses changes whose Origin is another host.
	server: { proxy: { '^/(notenwart/api|v1|login|app|aktujo)(/|$)': { target } } }
});
