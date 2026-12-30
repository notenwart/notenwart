// SPDX-License-Identifier: AGPL-3.0-or-later
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { Closed, Pdf, Unreadable, type Drawer } from './pdf.js';
import type { Asked } from './pdf-worker.js';

/** Stands in for the worker: page 1 breaks it, page 2 never ends. */
let started = 0;
let ended = 0;
let drawn: number[] = [];

function worker(sizes: [number, number][] | null = Array(4).fill([595, 842])): Drawer {
	started += 1;
	let over = false;
	const drawer: Drawer = {
		onmessage: null,
		onerror: null,
		terminate: () => {
			over = true;
			ended += 1;
		},
		postMessage: (asked: Asked) => {
			const answer = (data: unknown) =>
				queueMicrotask(() => {
					if (!over) drawer.onmessage?.call(drawer as Worker, { data } as MessageEvent);
				});
			if ('file' in asked) return answer({ sizes });
			const { page } = asked.region;
			drawn.push(page);
			if (page === 1) return queueMicrotask(() => drawer.onerror?.call(drawer as Worker, {} as ErrorEvent));
			if (page !== 2) answer({ bitmap: page });
		}
	};
	return drawer;
}

const region = (page: number) => ({ page, scale: 1, x: 0, y: 0, width: 1, height: 1 });

beforeEach(() => {
	[started, ended, drawn] = [0, 0, []];
	vi.useFakeTimers();
});
afterEach(() => vi.useRealTimers());

it('draws what is seen before what is drawn ahead', async () => {
	const pdf = await Pdf.open(new ArrayBuffer(1), worker);
	expect(pdf.sizes.length).toBe(4);
	await Promise.all([pdf.draw(region(3)), pdf.draw(region(0), true), pdf.draw(region(3))]);
	expect(drawn).toEqual([3, 3, 0]);
	expect(started).toBe(1);
});

it('goes on with a new worker after a page that broke the last, and does not try it again', async () => {
	const pdf = await Pdf.open(new ArrayBuffer(1), worker);
	await expect(pdf.draw(region(1))).rejects.toBeInstanceOf(Unreadable);
	expect(await pdf.draw(region(0))).toBe(0);
	await expect(pdf.draw(region(1))).rejects.toBeInstanceOf(Unreadable);
	expect([started, ended, drawn]).toEqual([2, 1, [1, 0]]);
});

it('ends a page that takes too long', async () => {
	const pdf = await Pdf.open(new ArrayBuffer(1), worker);
	const slow = expect(pdf.draw(region(2))).rejects.toBeInstanceOf(Unreadable);
	await vi.advanceTimersByTimeAsync(30_000);
	await slow;
	expect(ended).toBe(1);
});

it('is no PDF, or closed', async () => {
	await expect(Pdf.open(new ArrayBuffer(1), () => worker(null))).rejects.toBeInstanceOf(Unreadable);
	expect(ended).toBe(1);
	const pdf = await Pdf.open(new ArrayBuffer(1), worker);
	const waiting = [pdf.draw(region(2)), pdf.draw(region(0))].map((one) => expect(one).rejects.toBeInstanceOf(Closed));
	await vi.advanceTimersByTimeAsync(1);
	pdf.close();
	await Promise.all(waiting);
	await expect(pdf.draw(region(0))).rejects.toBeInstanceOf(Closed);
});

it('fetches the build the browser can run, once for all files', async () => {
	const empty = new Uint8Array([0, 97, 115, 109, 1, 0, 0, 0]);
	const fetched = vi.fn(async (_: string) => new Response(new Blob([empty]).stream().pipeThrough(new CompressionStream('gzip'))));
	const asked: Asked[] = [];
	vi.useRealTimers();
	vi.stubGlobal('fetch', fetched);
	vi.stubGlobal(
		'Worker',
		class {
			onmessage: ((event: unknown) => void) | null = null;
			terminate() {}
			postMessage(question: Asked) {
				asked.push(question);
				queueMicrotask(() => this.onmessage?.({ data: { sizes: [[595, 842]] } }));
			}
		}
	);
	const validate = vi.spyOn(WebAssembly, 'validate');
	try {
		for (const [can, file] of [
			[true, /\/pdf\.wasm\.gz/],
			[false, /\/pdf-plain\.wasm\.gz/]
		] as const) {
			vi.resetModules();
			fetched.mockClear();
			validate.mockReturnValue(can);
			const fresh = await import('./pdf.js');
			await fresh.Pdf.open(new ArrayBuffer(1));
			await fresh.Pdf.open(new ArrayBuffer(1));
			expect(fetched).toHaveBeenCalledOnce();
			expect(fetched.mock.calls[0]![0]).toMatch(file);
		}
		expect(asked.length).toBe(4);
		expect(asked.every((one) => 'file' in one && one.wasm instanceof WebAssembly.Module)).toBe(true);
	} finally {
		validate.mockRestore();
		vi.unstubAllGlobals();
	}
});
