// SPDX-License-Identifier: AGPL-3.0-or-later
// The pictures people chose for their accounts, which kernoid keeps. The server gives each only those they may see, and
// others' to nobody where the library shows none.
import { session } from './session.svelte.js';

const versions = $state<Record<string, string>>({});
let asked = false;

/** The address of someone's picture, if there is one; the first call asks the server for all. */
export function pictureOf(account: string): string | null {
	if (!asked && session.status && !session.status.local && !session.offline) {
		asked = true;
		void load();
	}
	const version = versions[account];
	return version ? `/v1/avatars/${account}?v=${version}` : null;
}

async function load() {
	const answer = await fetch('/v1/avatars').catch(() => null);
	if (!answer?.ok) return;
	const list = (await answer.json()) as { account: string; version: string }[];
	for (const { account, version } of list) versions[account] = version;
}

/** Asks anew, after the library changed whether it shows them. */
export function forgetPictures() {
	for (const account of Object.keys(versions)) delete versions[account];
	asked = false;
}
