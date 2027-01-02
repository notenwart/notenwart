<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- What an admin decides about the library as a whole. -->
<script lang="ts">
	import { API, api, message } from '#lib/api/index.js';
	import { notify } from '#lib/dialog.svelte.js';
	import { t } from '#lib/i18n/index.svelte.js';
	import { libraryLogo } from '#lib/looks.js';
	import { forgetPictures } from '#lib/pictures.svelte.js';
	import { isLocal, loadSession, session } from '#lib/session.svelte.js';
	import MoveLibrary from '#lib/components/MoveLibrary.svelte';
	import PictureField from '#lib/components/PictureField.svelte';

	const library = $derived(session.status?.library);
	let busy = $state(false);

	async function showPictures(pictures: boolean) {
		busy = true;
		const { error } = await api.PATCH('/notenwart/api/v1/library', { body: { pictures } });
		busy = false;
		if (error) notify(message(error), 'error');
		else notify(t('Saved.'));
		await loadSession();
		forgetPictures();
	}
</script>

<h1>{t('Settings')}</h1>

{#if library?.role !== 'admin'}
	<p class="muted">{t('Only admins change the settings.')}</p>
{:else}
	<h2>{t('Logo')}</h2>
	<p class="muted">
		{isLocal() ? t('Shown at the top of every page.') : t('Shown at the top of every page, to everyone in the library.')}
	</p>
	<PictureField
		name={library.name}
		url={libraryLogo(library)}
		path="{API}/library/logo"
		onchange={loadSession}
	/>

	{#if !isLocal()}
	<h2>{t('Pictures of people')}</h2>
	<label class="switch">
		<input
			type="checkbox"
			checked={library.pictures}
			disabled={busy}
			onchange={(event) => showPictures(event.currentTarget.checked)}
		/>
		{t('Show the pictures people chose for their accounts')}
	</label>
	<p class="muted">
		{t(
			'Members never see who else is in the library. Leaders and the staff see these pictures next to names; without them everyone has initials.'
		)}
	</p>
	{/if}

	<MoveLibrary />
{/if}

<style>
	h2 {
		margin-top: 2rem;
		font-size: 1.2rem;
	}
	.switch {
		display: flex;
		gap: 0.5rem;
		align-items: baseline;
	}
</style>
