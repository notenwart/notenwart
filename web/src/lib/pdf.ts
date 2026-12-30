// SPDX-License-Identifier: AGPL-3.0-or-later
// A PDF whose pages are drawn in a worker of its own (lib/pdf-worker.ts). A page that breaks the reader or takes too
// long ends the worker, not the app: the next page gets a new one.
import plain from './pdf-plain.wasm.gz?url';
import type { Answer, Asked, Region } from './pdf-worker.js';
import vectors from './pdf.wasm.gz?url';
import { hasSimd } from './simd.js';

/** How long one page may take. A slow phone needs a second or two for a large scan. */
const PATIENCE = 30_000;

/** The part of a worker that is used, so that a test can stand in for it. */
export type Drawer = Pick<Worker, 'postMessage' | 'terminate' | 'onmessage' | 'onerror'>;

export class Unreadable extends Error {}
/** The PDF was closed before the page was drawn. */
export class Closed extends Error {}

interface Wish {
	region: Region;
	ahead: boolean;
	done: (bitmap: ImageBitmap) => void;
	failed: (error: Error) => void;
}

/** Fetched and compiled once in the window (so the service worker intercepts it offline in Firefox too). */
let compiled: Promise<WebAssembly.Module> | null = null;
function loadWasm(): Promise<WebAssembly.Module> {
	return (compiled ??= (async () => {
		const response = await fetch(hasSimd() ? vectors : plain);
		if (!response.ok) throw new Error('no reader of PDFs');
		const file = await response.blob();
		// In development Vite says that it is packed, and the browser has unpacked it already.
		const [first] = new Uint8Array(await file.slice(0, 1).arrayBuffer());
		const bytes = first === 0x1f ? file.stream().pipeThrough(new DecompressionStream('gzip')) : file;
		return WebAssembly.compile(await new Response(bytes).arrayBuffer());
	})().catch((error: unknown) => {
		compiled = null;
		throw error;
	}));
}

/** A classic worker, as built. In development Vite serves the file as a module, which only a module worker can run. */
const defaultStart = (): Drawer =>
	import.meta.env.DEV
		? new Worker(new URL('./pdf-worker.ts', import.meta.url), { type: 'module' })
		: new Worker(new URL('./pdf-worker.ts', import.meta.url));

export class Pdf {
	/** The size of each page in points. */
	sizes: readonly (readonly [number, number])[] = [];
	#file: ArrayBuffer;
	#start: () => Drawer;
	#needsWasm: boolean;
	#worker: Drawer | null = null;
	#wishes: Wish[] = [];
	#busy = false;
	#closed = false;
	#cancel: (() => void) | null = null;
	/** Pages that broke the reader: they are not tried again. */
	#broken = new Set<number>();

	private constructor(file: ArrayBuffer, start: () => Drawer, needsWasm: boolean) {
		this.#file = file;
		this.#start = start;
		this.#needsWasm = needsWasm;
	}

	static async open(file: ArrayBuffer, start?: () => Drawer): Promise<Pdf> {
		const pdf = new Pdf(file, start ?? defaultStart, !start);
		try {
			await pdf.#ready();
		} catch (error) {
			pdf.close();
			throw error;
		}
		return pdf;
	}

	/** Draws a region of a page; what is only drawn `ahead` waits for everything that is not. */
	draw(region: Region, ahead = false): Promise<ImageBitmap> {
		return new Promise((done, failed) => {
			this.#wishes.push({ region, ahead, done, failed });
			void this.#work();
		});
	}

	close() {
		this.#closed = true;
		this.#cancel?.();
		this.#end();
		for (const wish of this.#wishes.splice(0)) wish.failed(new Closed());
	}

	async #work() {
		if (this.#busy) return;
		this.#busy = true;
		while (this.#wishes.length) {
			const next = Math.max(0, this.#wishes.findIndex((wish) => !wish.ahead));
			const [wish] = this.#wishes.splice(next, 1);
			if (!wish) break;
			const { region, done, failed } = wish;
			try {
				if (this.#broken.has(region.page)) throw new Unreadable();
				const worker = await this.#ready();
				const answer = await this.#ask(worker, { region }).catch((error: unknown) => {
					if (!(error instanceof Closed)) this.#broken.add(region.page);
					throw error;
				});
				if ('bitmap' in answer) done(answer.bitmap);
				else throw new Unreadable();
			} catch (error) {
				failed(error instanceof Error ? error : new Unreadable());
			}
		}
		this.#busy = false;
	}

	/** The worker with the file open, a new one if the last has ended. */
	async #ready(): Promise<Drawer> {
		if (this.#closed) throw new Closed();
		if (this.#worker) return this.#worker;
		const wasm = this.#needsWasm ? await loadWasm() : undefined;
		if (this.#closed) throw new Closed();
		const worker = (this.#worker = this.#start());
		const answer = await this.#ask(worker, wasm ? { file: this.#file, wasm } : { file: this.#file });
		if (!('sizes' in answer) || !answer.sizes) throw new Unreadable();
		this.sizes = answer.sizes;
		return worker;
	}

	#ask(worker: Drawer, asked: Asked): Promise<Answer> {
		return new Promise((resolve, reject) => {
			const fail = (error: Error) => {
				clearTimeout(timer);
				this.#cancel = null;
				this.#end();
				reject(error);
			};
			const timer = setTimeout(() => fail(new Unreadable()), PATIENCE);
			this.#cancel = () => fail(new Closed());
			worker.onmessage = ({ data }: MessageEvent<Answer>) => {
				clearTimeout(timer);
				this.#cancel = null;
				resolve(data);
			};
			worker.onerror = (event) => {
				event.preventDefault?.();
				fail(new Unreadable());
			};
			worker.postMessage(asked);
		});
	}

	#end() {
		this.#worker?.terminate();
		this.#worker = null;
	}
}
