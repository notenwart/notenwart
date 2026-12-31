// SPDX-License-Identifier: AGPL-3.0-or-later
import { expect, it, vi } from 'vitest';
import type { MyEnsemble, Status } from './api/index.js';
import { choose, offline, plan, wanted } from './offline.svelte.js';

/** The device's storage, in memory. */
const device = vi.hoisted(() => ({ notes: new Map<string, unknown>(), parts: new Map<string, { id: string }>() }));
vi.mock('./kept.js', () => ({
	note: async (key: string) => device.notes.get(key),
	putNote: async (key: string, value: unknown) => void device.notes.set(key, value),
	parts: async () => [...device.parts.values()],
	putPart: async (_turn: unknown, part: { id: string }) => void device.parts.set(part.id, part),
	removeParts: async (ids: string[]) => ids.forEach((id) => device.parts.delete(id)),
	wipe: async () => device.parts.clear()
}));
vi.mock('./api/index.js', () => ({ API: '/api', api: { GET: async () => ({ data: [] }) } }));

const part = (id: string, updated_at = '1') => ({ id, label: `Horn ${id}`, pages: 1, updated_at, marked_at: null as string | null });
const work = (id: string, ...parts: ReturnType<typeof part>[]) => ({ id, title: id, composer: 'C', arranger: 'A', parts });
const ensemble = (id: string, ...works: ReturnType<typeof work>[]) => ({ ensemble: { id }, works }) as unknown as MyEnsemble;

const music = [ensemble('band', work('march', part('1'), part('2'))), ensemble('choir', work('march', part('2')), work('song', part('3')))];

it('wants the parts of the chosen ensembles, each once', () => {
	expect([...wanted(music, []).keys()]).toEqual([]);
	expect([...wanted(music, ['band', 'choir']).keys()]).toEqual(['1', '2', '3']);
	expect(wanted(music, ['choir']).get('3')).toEqual({
		id: '3',
		label: 'Horn 3',
		updated_at: '1',
		marked: 'choir –;',
		work: 'song',
		title: 'song',
		by: 'C · arr. A'
	});
});

it('removes what is not shown any more, fetches what is new and names the rest anew', () => {
	const before = [...wanted(music, ['band', 'choir']).values()];
	const now = wanted([ensemble('band', work('march', part('2', '2'))), ensemble('choir', { ...work('song', part('3')), title: 'Lied' })], [
		'band',
		'choir'
	]);
	const todo = plan(before, now);
	expect(todo.remove).toEqual(['1']);
	expect(todo.fetch.map(({ id }) => id)).toEqual(['2']);
	expect(todo.rename.map(({ title }) => title)).toEqual(['Lied']);
	expect(plan(before, new Map()).remove).toEqual(['1', '2', '3']);
	expect(plan([...now.values()], now)).toEqual({ remove: [], fetch: [], mark: [], rename: [] });
});

it('fetches the markings when they are others, also by leaving another ensemble', () => {
	const marked = (id: string, at: string | null) => ensemble(id, work('march', { ...part('1'), marked_at: at }));
	const before = [...wanted([marked('band', '1'), marked('choir', '2')], ['band']).values()];
	const marks = (...music: MyEnsemble[]) => plan(before, wanted(music, ['band'])).mark.length;
	expect(marks(marked('band', '1'), marked('choir', '2'))).toBe(0);
	expect(marks(marked('band', '3'), marked('choir', '2'))).toBe(1);
	expect(marks(marked('band', '1'))).toBe(1);
	expect(marks(marked('band', null), marked('choir', '2'))).toBe(1);
});

it.each([
	['is not answered', () => new Promise<boolean>(() => {})],
	['is answered with yes', async () => true],
	['is answered with no', async () => false],
	['fails', () => Promise.reject(new Error('no'))]
])('fetches the parts at once when the question whether they may stay %s', async (_, answer) => {
	device.notes.clear();
	device.parts.clear();
	const persist = vi.fn(answer);
	vi.stubGlobal('navigator', { storage: { persist } });
	vi.stubGlobal('fetch', async () => new Response('%PDF'));
	try {
		await choose('band', true, {} as Status, music);
	} finally {
		vi.unstubAllGlobals();
	}
	expect(persist).toHaveBeenCalledOnce();
	expect([...device.parts.keys()]).toEqual(['1', '2']);
	expect(offline).toMatchObject({ ensembles: ['band'], parts: 2, failed: 0, progress: null });
});
