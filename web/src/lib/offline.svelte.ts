// SPDX-License-Identifier: AGPL-3.0-or-later
// Playing without a network: whoever chooses an ensemble keeps their parts of it on the device.
//
// The server decides what someone sees, and the device follows whenever it reaches it: parts they do not see any more
// are removed, new versions fetched. Signing out removes everything, and so does another account signing in. A session
// that has ended may be an account that was closed: the parts go, and come back when the same account signs in.
import { api, API, type MyEnsemble, type Status } from './api/index.js';
import { t } from './i18n/index.svelte.js';
import * as kept from './kept.js';
import type { KeptPart } from './kept.js';

export const offline = $state<{
	/** The ensembles chosen, by id. */
	ensembles: string[];
	/** How many parts are kept. */
	parts: number;
	/** While parts are fetched. */
	progress: { done: number; total: number } | null;
	/** How many could not be fetched the last time. */
	failed: number;
}>({ ensembles: [], parts: 0, progress: null, failed: 0 });

export function by({ composer, arranger }: { composer?: string | null; arranger?: string | null }): string {
	return [composer, arranger && t('arr. {name}', { name: arranger })].filter(Boolean).join(' · ');
}

/** The parts of the chosen ensembles, each once. */
export function wanted(music: MyEnsemble[], ensembles: string[]): Map<string, KeptPart> {
	const parts = new Map<string, KeptPart>();
	for (const { ensemble, works } of music) {
		if (!ensembles.includes(ensemble.id)) continue;
		for (const work of works)
			for (const { id, label, updated_at } of work.parts)
				parts.set(id, { id, label, updated_at, marked: '', work: work.id, title: work.title, by: by(work) });
	}
	// Through each ensemble they see it something else is written on a part, whichever ones they chose.
	for (const { ensemble, works } of music)
		for (const { id, marked_at } of works.flatMap((work) => work.parts)) {
			const part = parts.get(id);
			if (part) part.marked += `${ensemble.id} ${marked_at ?? '–'};`;
		}
	return parts;
}

/** What makes `there` what is wanted: parts to remove, to fetch, and to name anew; and whose markings to fetch. */
export function plan(there: KeptPart[], wanted: Map<string, KeptPart>) {
	const known = new Map(there.map((part) => [part.id, part]));
	const same = (a: KeptPart, b: KeptPart) => a.label === b.label && a.title === b.title && a.by === b.by;
	const todo = { remove: [] as string[], fetch: [] as KeptPart[], mark: [] as KeptPart[], rename: [] as KeptPart[] };
	for (const { id } of there) if (!wanted.has(id)) todo.remove.push(id);
	for (const part of wanted.values()) {
		const old = known.get(part.id);
		if (old?.updated_at !== part.updated_at) todo.fetch.push(part);
		else if (old.marked !== part.marked) todo.mark.push(part);
		else if (!same(old, part)) todo.rename.push(part);
	}
	return todo;
}

/** Whoever is signed in, as the server just said: what another account kept is removed. */
export async function remember(status: Status) {
	const { id } = status.account;
	const account = await kept.note('account');
	if (account !== undefined && account !== id) await kept.wipe(true);
	else if (!status.library) await kept.wipe(false);
	if (!status.library) return refresh();
	await kept.putNote('account', id);
	await refresh();
	// Without anything kept there is nothing to show without the server either.
	if (offline.ensembles.length) await kept.putNote('status', status);
}

/** Whose music is on the device, for when the server cannot be asked. */
export async function remembered(): Promise<Status | undefined> {
	const status = await kept.note('status');
	await refresh();
	return status;
}

async function refresh() {
	offline.ensembles = (await kept.note('ensembles')) ?? [];
	offline.parts = (await kept.parts()).length;
}

/** The session has ended, whoever ended it. */
export async function sessionEnded() {
	await kept.wipe(false);
	await refresh();
}

/** Someone signed out: nothing stays. */
export async function signedOut() {
	await kept.wipe(true);
	await refresh();
}

/** Keeps an ensemble's parts on the device from now on, or not any more. `music` is what the server just said. */
export async function choose(ensemble: string, on: boolean, status: Status, music: MyEnsemble[]) {
	const others = offline.ensembles.filter((id) => id !== ensemble);
	await kept.putNote('ensembles', on ? [...others, ensemble] : others);
	await kept.putNote('status', status);
	// Asks the browser not to make room with the music when the device is full. Firefox asks the person in turn, who may never
	// answer: the music does not wait for it.
	if (on) void navigator.storage?.persist?.().catch(() => false);
	await sync(music);
}

let running: Promise<void> = Promise.resolve();

/** Brings the device in step with the music as the server just said it, one run after the other. */
export function sync(music: MyEnsemble[]): Promise<void> {
	running = running.catch(() => {}).then(() => run(music));
	return running;
}

async function run(music: MyEnsemble[]) {
	const turn = await kept.note('turn');
	const there = new Set(music.map(({ ensemble }) => ensemble.id));
	const chosen = ((await kept.note('ensembles')) ?? []).filter((id) => there.has(id));
	await kept.putNote('ensembles', chosen);
	if (chosen.length) await kept.putNote('music', music);
	else await kept.wipe(false);
	const todo = plan(await kept.parts(), wanted(music, chosen));
	await kept.removeParts(todo.remove);
	for (const part of todo.rename) await kept.putPart(turn, part);
	await refresh();
	let failed = 0;
	try {
		const all = [...todo.fetch, ...todo.mark];
		for (const [done, part] of all.entries()) {
			offline.progress = { done, total: all.length };
			const file = done < todo.fetch.length ? await fetch(`${API}/parts/${part.id}/file`) : undefined;
			if (file?.status === 401) return await sessionEnded();
			const path = { part: part.id };
			const { data } = await api.GET('/notenwart/api/v1/parts/{part}/markings', { params: { path } });
			if (data && file?.ok !== false) await kept.putPart(turn, part, await file?.arrayBuffer(), data);
			else failed += 1;
		}
	} catch {
		// The network is gone; the rest comes the next time.
		failed += 1;
	} finally {
		offline.progress = null;
		offline.failed = failed;
	}
	await refresh();
}

/** A part the server does not show any more. */
export async function forget(part: string) {
	await kept.removeParts([part]);
	await refresh();
}
