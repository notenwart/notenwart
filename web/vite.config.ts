// SPDX-License-Identifier: AGPL-3.0-or-later
// The web app is built into the crate notenwart-web, which has it in the binary, and is at /notenwart/ there. In
// development `pnpm dev` serves it and passes everything else on to a `notenwart serve` – where NOTENWART_SERVER says, or
// at http://127.0.0.1:18080 –, so that signing in works too: open http://notenwart.localhost:5173/notenwart/, as the
// server knows itself by its name.
import { needed } from '@kernoid/pdf/shell';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { createHash } from 'node:crypto';
import { readdirSync, readFileSync } from 'node:fs';
import { dirname, relative, resolve } from 'node:path';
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
			// Both builds of what draws PDFs, by the names that @kernoid/pdf/shell knows them by.
			for (const simd of [false, true])
				if (files.filter((file) => file.endsWith('.gz') && needed(file, simd)).length !== 1) this.error('not both builds of @kernoid/pdf');
			const worker = bundle[WORKER];
			if (worker?.type !== 'chunk' || !LIST.test(worker.code)) this.error('no service worker');
			// It is a classic script, which cannot import.
			if (worker.imports.length) this.error('the service worker is more than one file');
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

const OUT = '../crates/notenwart-web/web';
const ASSETS = resolve(OUT, 'assets');

export default defineConfig({
	base: '/notenwart/',
	plugins: [svelte(), shell()],
	worker: {
		format: 'iife',
		// Vite writes the sources of a worker as if the build were in web/dist, scripts/licenses.py looks for them where it is.
		rolldownOptions: { output: { sourcemapPathTransform: (source, map) => relative(ASSETS, resolve(dirname(map), source)) } }
	},
	// Its worker and WebAssembly are found beside its code, from where the development server would otherwise take it away.
	optimizeDeps: { exclude: ['@kernoid/pdf'] },
	build: {
		outDir: OUT,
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
