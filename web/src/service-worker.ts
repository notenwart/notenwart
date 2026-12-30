// SPDX-License-Identifier: AGPL-3.0-or-later
// Lets the app start without a network: it keeps the app's own files, as the build lists them (vite.config.ts), and
// nothing the API answers. Sheet music is kept by lib/kept.ts, for whoever chose to.

/** What of a service worker's world is used here; its types and those of a page do not go together. */
interface World {
	addEventListener(type: 'install' | 'activate', on: (event: { waitUntil(work: Promise<unknown>): void }) => void): void;
	addEventListener(
		type: 'fetch',
		on: (event: { request: Request; respondWith(answer: Promise<Response>): void }) => void
	): void;
	skipWaiting(): Promise<void>;
	clients: { claim(): Promise<void> };
}

const world = self as unknown as World;
const { version, files }: { version: string; files: string[] } = JSON.parse('%SHELL%');
const BASE = '/notenwart/';
/** The build of what draws PDFs that this browser does not run (lib/simd.ts); main.ts says so in the address. */
const OTHER = location.search === '?plain' ? 'assets/pdf.wasm-' : 'assets/pdf-plain.wasm-';
const PREFIX = 'notenwart.app.';
const CACHE = PREFIX + version;
/** How long the network may take for the page itself before the kept one is shown: a hall with one bar of signal. */
const PATIENCE = 3000;

world.addEventListener('install', (event) => {
	const keep = async () => {
		const cache = await caches.open(CACHE);
		// Past the browser's own cache: under the same name there may be the file of an older version.
		const needed = files.filter((file) => !file.startsWith(OTHER)).map((file) => BASE + file);
		await cache.addAll([BASE, ...needed].map((url) => new Request(url, { cache: 'no-cache' })));
		await world.skipWaiting();
	};
	event.waitUntil(keep());
});

world.addEventListener('activate', (event) => {
	const tidy = async () => {
		for (const key of await caches.keys()) if (key.startsWith(PREFIX) && key !== CACHE) await caches.delete(key);
		await world.clients.claim();
	};
	event.waitUntil(tidy());
});

world.addEventListener('fetch', (event) => {
	const { request } = event;
	const url = new URL(request.url);
	if (request.method !== 'GET' || url.origin !== location.origin) return;
	if (!url.pathname.startsWith(BASE) || url.pathname.startsWith(`${BASE}api/`)) return;
	event.respondWith(request.mode === 'navigate' ? page(request) : file(request));
});

/** The page from the server, so that a new version is there at once; the kept one if the server does not answer. */
async function page(request: Request): Promise<Response> {
	const kept = await caches.match(BASE, { cacheName: CACHE });
	const asked = fetch(request);
	if (!kept) return asked;
	const late = new Promise<Response>((resolve) => setTimeout(() => resolve(kept), PATIENCE));
	const answered = asked.then((response) => (response.status >= 500 ? kept : response)).catch(() => kept);
	return Promise.race([answered, late]);
}

async function file(request: Request): Promise<Response> {
	return (await caches.match(request, { cacheName: CACHE, ignoreSearch: true })) ?? fetch(request);
}
