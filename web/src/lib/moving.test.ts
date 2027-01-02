// SPDX-License-Identifier: AGPL-3.0-or-later
import { afterEach, expect, test, vi } from 'vitest';
import { openLibrary, sendFiles } from './moving.js';

/** A ZIP with these files, stored as they are. */
function zip(files: Record<string, string>): Blob {
	const bytes = (text: string) => new TextEncoder().encode(text);
	const parts: Uint8Array[] = [];
	const list: Uint8Array[] = [];
	let at = 0;
	for (const [path, text] of Object.entries(files)) {
		const [name, content] = [bytes(path), bytes(text)];
		const [local, listed] = [new DataView(new ArrayBuffer(30)), new DataView(new ArrayBuffer(46))];
		local.setUint32(0, 0x04034b50, true);
		local.setUint16(26, name.length, true);
		listed.setUint32(0, 0x02014b50, true);
		listed.setUint32(20, content.length, true);
		listed.setUint32(24, content.length, true);
		listed.setUint16(28, name.length, true);
		listed.setUint32(42, at, true);
		parts.push(new Uint8Array(local.buffer), name, content);
		list.push(new Uint8Array(listed.buffer), name);
		at += 30 + name.length + content.length;
	}
	const end = new DataView(new ArrayBuffer(22));
	end.setUint32(0, 0x06054b50, true);
	end.setUint16(8, Object.keys(files).length, true);
	end.setUint16(10, Object.keys(files).length, true);
	end.setUint32(12, list.reduce((sum, one) => sum + one.length, 0), true);
	end.setUint32(16, at, true);
	return new Blob([...parts, ...list, new Uint8Array(end.buffer)] as BlobPart[]);
}

const named = {
	name: 'Mine',
	files: [
		{ sha256: 'aa', path: 'files/aa.pdf', name: 'März 1.pdf', size: 3, part: true },
		{ sha256: 'bb', path: 'files/bb.wav', name: 'b.wav', size: 1, part: false }
	]
};
const library = zip({ 'notenwart.json': JSON.stringify(named), 'files/aa.pdf': 'one', 'files/bb.wav': '2' });

afterEach(() => vi.unstubAllGlobals());

test('a library is read from its file', async () => {
	const opened = await openLibrary(library);
	expect(opened.name).toBe('Mine');
	expect(JSON.parse(await opened.rows.text())).toEqual(named);
	expect(await opened.files[0]!.read().then((file) => file.text())).toBe('one');
});

test('what is no library is said to be none', async () => {
	const without = zip({ 'notenwart.json': JSON.stringify(named), 'files/aa.pdf': 'one' });
	for (const file of [new Blob(['no zip']), zip({ 'a.pdf': 'a' }), zip({ 'notenwart.json': '{' }), without]) {
		await expect(openLibrary(file)).rejects.toThrow('This is no library that notenwart exported');
	}
});

test('only the files that are missing are sent', async () => {
	const sent: [string, string][] = [];
	vi.stubGlobal('fetch', async (path: string, { body }: { body: Blob }) => {
		sent.push([path, await body.text()]);
		return new Response(null, { status: 204 });
	});
	const shares: number[] = [];
	await sendFiles(await openLibrary(library), ['aa'], (share) => shares.push(share));
	expect(sent).toEqual([['/notenwart/api/v1/library/files/aa?name=M%C3%A4rz+1.pdf&part=true', 'one']]);
	expect(shares).toEqual([1]);

	vi.stubGlobal('fetch', async () => Response.json({ code: 'damaged' }, { status: 422 }));
	await expect(sendFiles(await openLibrary(library), ['bb'], () => {})).rejects.toThrow(
		'b.wav: A file in the library is damaged.'
	);
});
