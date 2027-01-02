// SPDX-License-Identifier: AGPL-3.0-or-later
// Who is signed in and where they stand, shared by all pages.
import { api, endSession, message, onClosed, openLocal, signIn, type Role, type Status } from './api/index.js';
import { notify } from './dialog.svelte.js';
import { t } from './i18n/index.svelte.js';
import { sendAll } from './markings.svelte.js';
import { offline, remember, remembered, signedOut, sync } from './offline.svelte.js';

export const session = $state<{
	status: Status | null;
	error: string;
	/** The server does not answer; what is shown is from this device. */
	offline: boolean;
	/** notenwart runs on this device and wants one of its links. */
	closed: boolean;
}>({ status: null, error: '', offline: false, closed: false });

onClosed(() => (session.closed = true));

/** Whether this is a library on this device, for one person: without accounts, other people and what there is for them. */
export function isLocal(): boolean {
	return !!session.status?.local;
}

let opening: Promise<void> | undefined;

export async function loadSession() {
	try {
		await (opening ??= openLocal());
		const { data, error, response } = await api.GET('/notenwart/api/v1/status');
		if (response.status >= 500) throw new Error('no answer');
		session.offline = false;
		if (response.ok) session.closed = false;
		// First what another account left here goes.
		if (data && !data.local) await remember(data).catch(() => {});
		session.status = data ?? null;
		// Without a session the browser is on its way to the sign-in page.
		session.error = data || response.status === 401 ? '' : message(error);
		if (data?.library) await sendAll().catch(() => {});
		if (data?.library && offline.ensembles.length) {
			const music = await api.GET('/notenwart/api/v1/music');
			if (music.data) await sync(music.data);
		}
	} catch {
		// What was already asked stays; else what is known here.
		const status = session.status ?? (await remembered().catch(() => undefined));
		session.status = status ?? null;
		session.offline = !!status;
		session.error = status ? '' : t('The server does not answer.');
	}
}

/** Asks again when the device is back on the network, or its owner back at the app. */
export function watchNetwork(): () => void {
	const back = () => {
		if (document.visibilityState === 'visible' && (session.offline || offline.ensembles.length)) void loadSession();
	};
	const gone = () => (session.offline = !!session.status);
	addEventListener('online', back);
	addEventListener('offline', gone);
	document.addEventListener('visibilitychange', back);
	return () => {
		removeEventListener('online', back);
		removeEventListener('offline', gone);
		document.removeEventListener('visibilitychange', back);
	};
}

export async function signOut() {
	const ended = await endSession().catch(() => false);
	// Also without a network: whoever signs out leaves the device to somebody else.
	await signedOut().catch(() => {});
	if (ended) signIn();
	else notify(t('Something went wrong. Try again.'), 'error');
}

export const roleNames: Record<Role, string> = {
	admin: 'Admin',
	library: 'Library staff',
	leader: 'Leader',
	member: 'Member'
};

/** Whether whoever is signed in changes the library and every ensemble. */
export function isStaff(): boolean {
	const role = session.status?.library?.role;
	return role === 'admin' || role === 'library';
}

/** Whether they see works in full: the staff all of them, leaders those of their ensembles. */
export function readsLibrary(): boolean {
	return isStaff() || session.status?.library?.role === 'leader';
}
