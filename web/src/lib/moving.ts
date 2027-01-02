// SPDX-License-Identifier: AGPL-3.0-or-later
// A library as a file, to take it from one place to another. The file is a ZIP; it is read here, and only what is not at the
// server yet is sent, file by file.
import { API, headers, message, type LibraryImport } from './api/index.js';
import { t } from './i18n/index.svelte.js';
import { readZip, type Zipped } from './zip.js';

/** What of `notenwart.json` is of use here; the server reads the rest. */
interface Named {
	name: string;
	files: { sha256: string; path: string; name: string; size: number; part: boolean }[];
}

export interface Library {
	name: string;
	/** `notenwart.json`, as it is. */
	rows: Blob;
	files: (Named['files'][number] & { read: Zipped['read'] })[];
}

/** Reads what is in the file. Fails if it is no library. */
export async function openLibrary(file: Blob): Promise<Library> {
	try {
		const there = new Map((await readZip(file)).map((zipped) => [zipped.path, zipped]));
		const rows = await there.get('notenwart.json')!.read();
		const { name, files } = JSON.parse(await rows.text()) as Named;
		return { name, rows, files: files.map((one) => ({ ...one, read: there.get(one.path)!.read })) };
	} catch {
		throw new Error(t('This is no library that notenwart exported, or it is damaged.'));
	}
}

/** Has the server read it in, or with `trial` say what it would do. */
export async function importLibrary({ rows }: Library, trial: boolean): Promise<LibraryImport> {
	const answer = await fetch(`${API}/library/import?trial=${trial}`, {
		method: 'POST',
		headers: { ...headers, 'content-type': 'application/json' },
		body: rows
	});
	const said = await answer.json().catch(() => null);
	if (!answer.ok) throw new Error(message(said));
	return said;
}

/** Sends the files the server said are missing; `onprogress` gets the share of them that is there. */
export async function sendFiles({ files }: Library, missing: string[], onprogress: (share: number) => void) {
	const wanted = new Set(missing);
	const left = files.filter((file) => wanted.has(file.sha256));
	const all = left.reduce((sum, file) => sum + file.size, 0);
	let sent = 0;
	for (const file of left) {
		const query = new URLSearchParams({ name: file.name, part: String(file.part) });
		const answer = await fetch(`${API}/library/files/${file.sha256}?${query}`, {
			method: 'PUT',
			headers: { ...headers, 'content-type': 'application/octet-stream' },
			body: await file.read()
		});
		if (!answer.ok) throw new Error(`${file.name}: ${message(await answer.json().catch(() => null))}`);
		onprogress((sent += file.size) / all);
	}
}
