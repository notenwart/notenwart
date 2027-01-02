<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	import { api, message, type Language } from '#lib/api/index.js';
	import { i18n, locales, t } from '#lib/i18n/index.svelte.js';
	import { at, goto } from '#lib/router.svelte.js';
	import { isLocal, loadSession } from '#lib/session.svelte.js';

	let name = $state('');
	let language = $state<Language>(i18n.locale);
	let busy = $state(false);
	let error = $state('');

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		busy = true;
		error = '';
		const { error: failure } = await api.POST('/notenwart/api/v1/library', { body: { name, language } });
		busy = false;
		if (failure) {
			error = message(failure);
			return;
		}
		await loadSession();
		await goto(at(isLocal() ? '/works' : '/people'), { replaceState: true });
	}
</script>

<h1>{t('Set up the library')}</h1>
<p>
	{isLocal()
		? t('It stays on this computer. No account, no server.')
		: t('Your organisation gets one library. You become its first admin and add everyone else next.')}
</p>

<form onsubmit={submit}>
	<label>
		{t('Name of the library')}
		<input bind:value={name} required maxlength="120" />
	</label>
	<label>
		{t('Language of instruments and roles')}
		<select bind:value={language}>
			{#each Object.entries(locales) as [code, label] (code)}
				<option value={code}>{label}</option>
			{/each}
		</select>
	</label>
	{#if error}<p class="error">{error}</p>{/if}
	<button class="primary" disabled={busy}>{t('Set up')}</button>
</form>

<style>
	form {
		display: grid;
		gap: 1rem;
		max-width: 26rem;
	}
	label {
		display: grid;
		gap: 0.3rem;
	}
	button {
		justify-self: start;
	}
</style>
