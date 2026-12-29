<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	import { api, message, problems, type ImportResult } from '#lib/api/index.js';
	import { decode, parse, toCsv, toPeople, type PersonRow } from '#lib/csv.js';
	import { download } from '#lib/download.js';
	import { i18n, plural, t } from '#lib/i18n/index.svelte.js';

	interface Props {
		/** Called after a successful import, to reload the list of people. */
		onimported: () => void;
	}

	let { onimported }: Props = $props();

	let fileName = $state('');
	let rows = $state<PersonRow[]>([]);
	let problem = $state('');
	let check = $state<ImportResult | null>(null);
	let done = $state<ImportResult | null>(null);
	let busy = $state(false);
	let progress = $state(0);
	let error = $state('');

	async function choose(event: Event) {
		const input = event.currentTarget as HTMLInputElement;
		const file = input.files?.[0];
		input.value = '';
		if (!file) return;
		reset();
		fileName = file.name;
		const table = toPeople(parse(decode(new Uint8Array(await file.arrayBuffer()))));
		if (table.problem) {
			problem = t(table.problem);
			return;
		}
		rows = table.rows;
		check = await send(true);
	}

	async function send(trial: boolean, some = rows): Promise<ImportResult | null> {
		busy = true;
		error = '';
		try {
			const { data, error: failure } = await api.POST('/notenwart/api/v1/people/import', {
				body: { rows: some, trial }
			});
			if (!data) error = message(failure);
			return data ?? null;
		} catch {
			error = t('The server does not answer.');
			return null;
		} finally {
			busy = false;
		}
	}

	/** Rows in one request. Adding people takes the server long, so that all at once would run into a time-out. */
	const PORTION = 20;

	async function run() {
		const all: ImportResult = { done: true, rows: [], new_ensembles: 0 };
		for (let from = 0; from < rows.length; from += PORTION) {
			progress = from;
			const result = await send(false, rows.slice(from, from + PORTION));
			// Whatever is in already is kept, with its links; the same file can be chosen again for the rest.
			if (!result?.done) {
				error ||= t('Something went wrong. Try again.');
				break;
			}
			all.rows.push(...result.rows);
			all.new_ensembles += result.new_ensembles;
		}
		progress = 0;
		check = null;
		if (all.rows.length) {
			done = all;
			onimported();
		}
	}

	function reset() {
		fileName = '';
		rows = [];
		problem = '';
		check = null;
		done = null;
		error = '';
	}

	function template() {
		const [file, table] =
			i18n.locale === 'de'
				? [
						'personen-vorlage.csv',
						[
							['Name', 'E-Mail', 'Rolle', 'Ensemble', 'Instrument', 'Stimme'],
							['Anna Beispiel', 'anna@example.org', 'Mitglied', 'Blasorchester', 'Trompete', '2']
						]
					]
				: i18n.locale === 'pl'
					? [
							'osoby-szablon.csv',
							[
								['Imię i nazwisko', 'Email', 'Rola', 'Zespół', 'Instrument', 'Głos'],
								['Anna Przykład', 'anna@example.org', 'Członek', 'Orkiestra dęta', 'Trąbka', '2']
							]
						]
					: [
							'people-template.csv',
							[
								['Name', 'Email', 'Role', 'Ensemble', 'Instrument', 'Part'],
								['Anna Example', 'anna@example.org', 'member', 'Concert band', 'Trumpet', '2']
							]
						];
		download(file, toCsv(table));
	}

	function links() {
		if (!done) return;
		const lines = done.rows.flatMap((result, i) => {
			const row = rows[i];
			return result.link && row ? [[row.name, row.address, result.link.url]] : [];
		});
		const header = [t('Name'), t('Email'), t('Link to choose a password')];
		download('links.csv', toCsv([header, ...lines]));
	}

	function count(result: ImportResult | null, outcome: string) {
		return result?.rows.filter((row) => row.outcome === outcome).length ?? 0;
	}

	const wrong = $derived(
		check?.rows.flatMap((row, i) => (row.problem ? [{ i, problem: row.problem }] : [])) ?? []
	);
	const fresh = $derived(count(check, 'new'));
	const joining = $derived(count(check, 'added'));
	const made = $derived(count(done, 'new'));
</script>

<section class="import">
	<h2>{t('Import from a table')}</h2>
	<p class="muted">
		{t(
			'A CSV file from Excel, LibreOffice or Numbers with the columns Name and Email, optionally Role, Ensemble, Instrument and Part. One row per person and ensemble.'
		)}
		<button class="link" onclick={template}>{t('Download a template')}</button>
	</p>
	<label class="file">
		<input type="file" accept=".csv,text/csv,text/plain" onchange={choose} />
		<span class="button">{t('Choose CSV file …')}</span>
		{#if fileName}<span class="muted">{fileName}</span>{/if}
	</label>

	{#if problem}<p class="error">{problem}</p>{/if}
	{#if error}<p class="error">{error}</p>{/if}
	{#if busy}
		<p class="muted">
			{progress ? t('{n} of {all} rows are in …', { n: progress, all: rows.length }) : t('Working …')}
		</p>
	{/if}

	{#if check && !busy}
		<p>
			{plural(rows.length, '{n} row', '{n} rows')} ·
			{plural(fresh, '{n} new account', '{n} new accounts')} ·
			{plural(joining, '{n} account comes in', '{n} accounts come in')} ·
			{plural(check.new_ensembles, '{n} new ensemble', '{n} new ensembles')}
		</p>
		{#if wrong.length}
			<p class="error">
				{plural(
					wrong.length,
					'{n} row has a problem. Fix the file and choose it again – nothing was imported.',
					'{n} rows have a problem. Fix the file and choose it again – nothing was imported.'
				)}
			</p>
			<table>
				<thead>
					<tr><th>{t('Row')}</th><th>{t('Name')}</th><th>{t('Email')}</th><th>{t('Problem')}</th></tr>
				</thead>
				<tbody>
					{#each wrong as row (row.i)}
						<tr>
							<!-- As the spreadsheet counts them: the header is the first. -->
							<td>{row.i + 2}</td>
							<td>{rows[row.i]?.name}</td>
							<td>{rows[row.i]?.address}</td>
							<td class="error">{t(problems[row.problem])}</td>
						</tr>
					{/each}
				</tbody>
			</table>
		{:else}
			<div class="actions">
				<button class="primary" onclick={run}>
					{plural(rows.length, 'Import {n} row', 'Import {n} rows')}
				</button>
				<button onclick={reset}>{t('Cancel')}</button>
			</div>
		{/if}
	{/if}

	{#if done && !busy}
		<p>{plural(done.rows.length, '{n} row is in.', '{n} rows are in.')} {plural(made, '{n} new account', '{n} new accounts')}</p>
		{#if made}
			<div class="actions">
				<button class="primary" onclick={links}>{t('Download the links (CSV)')}</button>
				<button onclick={reset}>{t('Close')}</button>
			</div>
			<p class="muted">
				{t(
					'With their link each person chooses a password, once, within a day. The links are shown only now; a new one can be made for each person above.'
				)}
			</p>
		{/if}
	{/if}
</section>

<style>
	.import {
		margin-top: 2.5rem;
		padding-top: 1rem;
		border-top: 1px solid var(--line);
	}
	h2 {
		font-size: 1.2rem;
	}
	.file input {
		display: none;
	}
	.file {
		display: inline-flex;
		align-items: center;
		gap: 0.75rem;
		cursor: pointer;
	}
	.button {
		border: 1px solid var(--line);
		background: var(--surface);
		border-radius: 6px;
		padding: 0.45rem 0.9rem;
	}
	.actions {
		display: flex;
		gap: 0.5rem;
		margin: 0.75rem 0;
	}
	table {
		width: 100%;
		border-collapse: collapse;
		font-size: 0.9em;
	}
	th,
	td {
		text-align: left;
		padding: 0.35rem 0.5rem 0.35rem 0;
		border-bottom: 1px solid var(--line);
	}
</style>
