// SPDX-License-Identifier: AGPL-3.0-or-later
// Typed client for the API in ../api/openapi.json. Regenerate the types with `pnpm api`.
import { createClient } from '@kernoid/sdk/openapi';
import type { components, paths } from './schema.js';
import { wipe } from '../kept.js';
import { t } from '../i18n/index.svelte.js';

/** Where the API is. */
export const API = '/notenwart/api/v1';

/** Says that a request comes from this app: kernoid takes changes over a session cookie only with it. */
export const headers = { 'kernoid-csrf': '1' };

export const api = createClient<paths>({ baseUrl: '', headers });

/** Where one signs in, and comes back from. */
export function signIn() {
	const next = encodeURIComponent(location.pathname + location.search);
	location.assign(`/login/account?next=${next}`);
}

/** What to do when `notenwart local` takes this browser for nobody: it has no page to sign in at. */
let closed = () => {};
export function onClosed(tell: () => void) {
	closed = tell;
}

// An expired or revoked session: sign in again. What was kept for playing offline is removed before; it comes back for
// the same account.
api.use({
	async onResponse({ response }) {
		if (response.status !== 401) return;
		const answer = (await response.clone().json().catch(() => null)) as { code?: string } | null;
		if (answer?.code === 'local_closed') return closed();
		void wipe(false)
			.catch(() => {})
			.then(signIn);
	}
});

/** Opens `notenwart local` in this browser, if the address has the code of one of its links; then it has it no more. */
export async function openLocal() {
	const code = new URLSearchParams(location.hash.slice(1)).get('open');
	if (!code) return;
	history.replaceState(history.state, '', location.pathname + location.search);
	// Without an answer, or with an old code, the next request says so.
	await fetch(`${API}/local/open`, {
		method: 'POST',
		headers: { 'content-type': 'application/json' },
		body: JSON.stringify({ code })
	}).catch(() => null);
}

/** Ends the session at the server; true if it did. */
export async function endSession(): Promise<boolean> {
	const response = await fetch('/v1/sessions/current', { method: 'DELETE', headers });
	return response.ok || response.status === 401;
}

type Schemas = components['schemas'];
export type Status = Schemas['StatusView'];
export type Role = Schemas['Role'];
export type Language = Schemas['Language'];
export type Person = Schemas['PersonView'];
export type PeopleChange = Schemas['PeopleChange'];
export type PasswordLink = Schemas['PasswordLink'];
export type ImportResult = Schemas['ImportResult'];
export type RowProblem = Schemas['RowProblem'];
export type Instrument = Schemas['InstrumentView'];
export type NewInstrument = Schemas['NewInstrument'];
export type InstrumentFamily = Schemas['FamilyView'];
export type Ensemble = Schemas['EnsembleView'];
export type EnsembleDetail = Schemas['EnsembleDetail'];
export type EnsembleMember = Schemas['MemberView'];
export type Plays = Schemas['PlaysView'];
export type MyEnsemble = Schemas['MyEnsemble'];
export type Programme = Schemas['ProgrammeView'];
export type ProgrammeItem = Schemas['ItemView'];
export type NewItem = Schemas['NewItem'];
export type Layer = Schemas['LayerView'];
export type Stroke = Schemas['Stroke'];
export type GuestLink = Schemas['GuestLinkView'];
export type GuestView = Schemas['GuestView'];
export type System = Schemas['SystemView'];
export type Loan = Schemas['LoanView'];
export type Recording = Schemas['RecordingView'];
export type AboutRecording = Schemas['AboutRecording'];
export type Grant = Schemas['GrantView'];
export type Candidate = Schemas['CandidateView'];
export type Work = Schemas['WorkView'];
export type WorkEntry = Schemas['WorkEntry'];
export type WorkDetail = Schemas['WorkDetail'];
export type NewWork = Schemas['NewWork'];
export type Suggestions = Schemas['SuggestionsView'];
export type Source = Schemas['SourceView'];
export type Part = Schemas['PartView'];
export type PlayedPart = Schemas['PlayedPart'];
export type LibraryImport = Schemas['LibraryImport'];
export type Recognition = Schemas['RecognitionView'];
export type Proposal = Schemas['ProposalView'];

/** What the server refuses, by its code. */
export const refusals: Record<string, string> = {
	server_only: 'This is for a library with other people, on a server.',
	not_empty: 'There are works or ensembles here already. A library is imported into an empty one.',
	no_library: 'This is no library that notenwart exported, or it is damaged.',
	other_format: 'The file is from another version of notenwart. Use the same version at both places.',
	here_already: 'This library is at this server already.',
	files_missing: 'Not all files have arrived. Try again.',
	damaged: 'A file in the library is damaged.',
	step: 'This step is recognised by itself.',
	unknown_guest_link: 'There is no such link any more.',
	guest_parts: 'A link has 1 to 200 parts of works the ensemble plays, and ends within a year.',
	no_such_link: 'This link does not work, or not any more. Ask whoever gave it to you.',
	wait: 'Too many links that do not work were tried from here. Wait a while and try again.',
	unknown_loan: 'There is no such loan.',
	loan: 'Say what is lent, 1 to 999 copies of it, and at most 300 characters as a note.',
	borrower: 'Say who borrows it: someone in the library, or a name.',
	lent: 'Printed parts of the work are lent. Take them back first.',
	not_audio: 'This is no audio file: MP3, M4A, AAC, WAV, FLAC, Ogg, Opus, WebM or AIFF.',
	unknown_recording: 'There is no such recording.',
	changed: 'Somebody has written here meanwhile. Look at it again.',
	markings: 'More does not fit on one part. What was written last was not saved.',
	not_set_up: 'The organisation has no library yet.',
	set_up_already: 'The library is set up already.',
	not_in_library: 'You are not in the library of your organisation.',
	needs_admin: 'Only admins may do this.',
	needs_staff: 'Only admins and the library role may do this.',
	needs_administrator: 'Only an administrator of the organisation may do this.',
	needs_accounts: 'This person has signed in before. A new link to choose a password takes the right to manage the accounts of the organisation.',
	has_more_rights: 'This account has rights you do not have.',
	last_admin: 'The library needs an admin: give someone else the role first.',
	oneself: 'You cannot take yourself out of the library.',
	unknown_person: 'This person is not in the library any more.',
	already_there: 'This person is in the library already.',
	name: 'A name has 1 to 120 characters.',
	address: 'This is not an email address.',
	address_in_use: 'This address is in use at this server by somebody else.',
	rows: 'One import has 1 to 2000 rows.',
	needs_leader: 'Only admins, the library staff and leaders may see this.',
	needs_leading: 'Only whoever leads the ensemble and the library staff may do this.',
	members_do_not_lead: 'Whoever leads an ensemble needs the role leader or a higher one first.',
	unknown_work: 'There is no such work any more.',
	unknown_source: 'There is no such file any more.',
	unknown_page: 'The file has no such page.',
	unknown_part: 'There is no such part any more.',
	unknown_instrument: 'There is no such instrument any more.',
	unknown_family: 'There is no such family any more.',
	unknown_ensemble: 'There is no such ensemble, or you are not in it.',
	no_such_source: 'The file is not there any more.',
	no_such_instrument: 'There is no such instrument any more.',
	no_such_family: 'There is no such family any more.',
	name_taken: 'There is one with this name already.',
	in_use: 'It is in use and cannot be deleted.',
	into_itself: 'An instrument is not merged into itself.',
	title: 'A title has 1 to 300 characters.',
	difficulty: 'A difficulty is 1 to 6.',
	duration: 'Write the duration as minutes:seconds, e.g. 4:30.',
	label: 'A label has 1 to 120 characters.',
	number: 'Part numbers start at 1.',
	pages: 'A part has at least one page of its file, and none twice.',
	not_ready: 'This is being prepared for you. Try again in a moment.',
	not_read: 'The file is still being read. Try again in a while.',
	unreadable: 'The text of this file cannot be read.',
	not_grantable: 'The ensemble does not play this work, or this person is not in it.',
	unknown_grant: 'This part was taken back already.',
	key: 'A key has at most 10 characters.',
	aliases: 'An instrument has at most 30 other names.',
	plays_twice: 'They play this already.',
	uploaded_already: 'The work has this file already.',
	not_pdf: 'This is no PDF that can be read.',
	no_logo: 'There is no logo any more.',
	no_picture: 'A logo is a PNG, JPEG or WebP of at most 1 MiB.',
	look: 'A symbol is an emoji, a colour like #1d2b45.',
	unknown_programme: 'There is no such programme, or you are not in its ensemble.',
	date: 'This is no day of the calendar.',
	time: 'This is no time of day.',
	venue: 'A venue has at most 200 characters.',
	items: 'A programme has at most 200 works and breaks: no work twice, breaks of at most a day, notes of at most 300 characters.',
	too_large: 'The file is larger than this server allows.'
};

/** What is wrong with a row of an imported table. */
export const problems: Record<RowProblem, string> = {
	no_name: 'A name has 1 to 120 characters.',
	bad_address: 'This is not an email address.',
	unknown_role: 'Unknown role.',
	two_roles: 'An earlier row gives this person another role.',
	address_in_use: 'This address is in use at this server by somebody else.',
	ensemble_name: 'The name of an ensemble has at most 120 characters.',
	instrument_without_ensemble: 'An instrument needs an ensemble.',
	unknown_instrument: 'Unknown instrument.',
	number_without_instrument: 'A part number needs an instrument.',
	bad_number: 'Part numbers start at 1.'
};

/** What to tell people about an answer that is no success. */
export function message(error: unknown): string {
	const { code, error: said } = (error ?? {}) as { code?: string; error?: string };
	const known = code ? refusals[code] : undefined;
	return known ? t(known) : (said ?? t('Something went wrong. Try again.'));
}
