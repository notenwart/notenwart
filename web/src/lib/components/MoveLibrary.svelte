<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Taking the library elsewhere, and reading one in that was taken out. -->
<script lang="ts">
	import { API, type LibraryImport } from '#lib/api/index.js';
	import { notify } from '#lib/dialog.svelte.js';
	import { i18n, t } from '#lib/i18n/index.svelte.js';
	import { importLibrary, openLibrary, sendFiles, type Library } from '#lib/moving.js';
	import { at, goto } from '#lib/router.svelte.js';
	import { isLocal, loadSession } from '#lib/session.svelte.js';

	let library = $state.raw<Library | null>(null);
	let found = $state.raw<LibraryImport | null>(null);
	let busy = $state(false);
	let share = $state(0);
	let error = $state('');

	const counted = $derived(
		found
			? (
					[
						[t('Works'), found.works],
						[t('Parts'), found.parts],
						[t('Recordings'), found.recordings],
						[t('Ensembles'), found.ensembles],
						[t('Programmes'), found.programmes],
						[t('Loans'), found.loans]
					] as const
				).filter(([, count]) => count)
			: []
	);

	// Leaving the page would stop it halfway; chosen again, the file goes on from there.
	$effect(() => {
		if (!busy) return;
		const stay = (event: BeforeUnloadEvent) => event.preventDefault();
		window.addEventListener('beforeunload', stay);
		return () => window.removeEventListener('beforeunload', stay);
	});

	async function run(work: () => Promise<void>) {
		busy = true;
		error = '';
		try {
			await work();
		} catch (failure) {
			error = failure instanceof TypeError ? t('The server does not answer.') : (failure as Error).message;
		}
		busy = false;
	}

	function pick(event: Event & { currentTarget: HTMLInputElement }) {
		const file = event.currentTarget.files?.[0];
		event.currentTarget.value = '';
		if (!file) return;
		library = found = null;
		run(async () => {
			const opened = await openLibrary(file);
			found = await importLibrary(opened, true);
			library = opened;
		});
	}

	function start() {
		const chosen = library;
		if (!chosen) return;
		run(async () => {
			share = 0;
			const { missing } = await importLibrary(chosen, true);
			await sendFiles(chosen, missing, (now) => (share = now));
			share = 1;
			await importLibrary(chosen, false);
			busy = false;
			notify(t('The library is here.'));
			await loadSession();
			await goto(at('/works'));
		});
	}
</script>

{#if isLocal()}
	<h2>{t('Export')}</h2>
	<p class="muted">
		{t(
			'Everything in one file: works, parts, recordings, ensembles, programmes, loans and what you wrote on your parts. Keep it as a backup, or import it at the server of your organisation. A copy of the folder itself cannot be opened without its key.'
		)}
	</p>
	<p class="muted"><strong>{t('The file is not encrypted: whoever has it can read everything in it.')}</strong></p>
	<a class="button" href="{API}/local/export" download>{t('Export the library')}</a>
{/if}

<h2>{t('Import a library')}</h2>
<p class="muted">
	{t(
		'For a file that notenwart exported on one computer. It goes into a library without works and ensembles; its instruments replace the ones here.'
	)}
</p>
<label class="button" class:disabled={busy}>
	{t('Choose a file')}
	<input type="file" accept=".notenwart,.zip" disabled={busy} onchange={pick} />
</label>

{#if error}<p class="error" role="alert">{error}</p>{/if}

{#if library && found}
	<h3>{library.name}</h3>
	<ul>
		{#each counted as [label, count] (label)}
			<li>{label}: {count.toLocaleString(i18n.locale)}</li>
		{/each}
	</ul>
	{#if busy}
		<progress value={share} aria-label={t('Import a library')}></progress>
	{:else}
		<button class="primary" onclick={start} {@attach (button) => button.scrollIntoView({ block: 'nearest' })}>
			{t('Import')}
		</button>
	{/if}
{/if}

<style>
	h2 {
		margin-top: 2rem;
		font-size: 1.2rem;
	}
	.button input {
		position: absolute;
		opacity: 0;
		width: 1px;
		height: 1px;
	}
	.button:focus-within {
		outline: 2px solid var(--accent);
		outline-offset: 2px;
	}
	.disabled {
		opacity: 0.5;
	}
	progress {
		width: min(26rem, 100%);
	}
</style>
