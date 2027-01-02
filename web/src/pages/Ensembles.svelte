<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	import { at, goto } from '#lib/router.svelte.js';
	import { api, message, type Ensemble } from '#lib/api/index.js';
	import { isLocal, isStaff, session } from '#lib/session.svelte.js';
	import { t } from '#lib/i18n/index.svelte.js';
	import { ensembleLogo } from '#lib/looks.js';
	import Look from '#lib/components/Look.svelte';
	import DataTable, { type Column } from '#lib/components/DataTable.svelte';

	let ensembles = $state<Ensemble[] | null>(null);
	let error = $state('');
	let name = $state('');
	let busy = $state(false);

	const columns = $derived<Column<Ensemble>[]>([
		{ id: 'name', label: t('Name'), value: (e) => e.name },
		{ id: 'description', label: t('Description'), value: (e) => e.description, wide: true },
		...(isLocal() ? [] : [{ id: 'members', label: t('Members'), value: (e: Ensemble) => e.members, align: 'right' as const }]),
		{ id: 'works', label: t('Works'), value: (e) => e.works, align: 'right' }
	]);

	$effect(() => {
		api.GET('/notenwart/api/v1/ensembles').then(({ data, error: failure }) => {
			if (data) ensembles = data;
			else error = message(failure);
		});
	});

	async function create(event: SubmitEvent) {
		event.preventDefault();
		busy = true;
		const { data, error: failure } = await api.POST('/notenwart/api/v1/ensembles', { body: { name } });
		busy = false;
		if (data) await goto(at(`/ensembles/${data.id}`));
		else error = message(failure);
	}
</script>

<h1>{t('Ensembles')}</h1>

{#if isStaff()}
	<form class="create" onsubmit={create}>
		<input
			placeholder={t('Name of a new ensemble, class or course')}
			bind:value={name}
			required
			maxlength="120"
		/>
		<button class="primary" disabled={busy || !name.trim()}>{t('Create')}</button>
	</form>
{/if}

{#if error}<p class="error">{error}</p>{/if}

{#if ensembles === null}
	<p class="muted">{t('Loading…')}</p>
{:else if ensembles.length === 0}
	<p class="muted">
		{isStaff() ? t('No ensembles yet.') : t('You are not in an ensemble yet.')}
	</p>
{:else}
	<DataTable
		id="ensembles"
		rows={ensembles}
		key={(e) => e.id}
		{columns}
		filterPlaceholder={t('Filter …')}
	>
		{#snippet cell(ensemble, column)}
			{#if column.id === 'name'}
				<a class="named" href={at(`/ensembles/${ensemble.id}`)}>
					<Look
						name={ensemble.name}
						url={ensembleLogo(ensemble)}
						symbol={ensemble.symbol}
						colour={ensemble.colour}
						size={28}
						square
					/>
					<strong>{ensemble.name}</strong>
				</a>
			{:else if column.id === 'description'}
				<span class="muted">{ensemble.description ?? ''}</span>
			{:else}
				{column.value(ensemble) ?? ''}
			{/if}
		{/snippet}
	</DataTable>
{/if}

<style>
	.create {
		display: flex;
		flex-wrap: wrap;
		gap: 0.5rem;
		margin-bottom: 1rem;
	}
	.create input {
		flex: 1 1 16rem;
	}
	.named {
		display: inline-flex;
		align-items: center;
		gap: 0.6rem;
	}
	a {
		color: var(--text);
		text-decoration: none;
	}
	a:hover {
		text-decoration: underline;
	}
</style>
