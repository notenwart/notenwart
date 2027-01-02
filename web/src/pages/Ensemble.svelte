<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	import { at, goto, page } from '#lib/router.svelte.js';
	import {
		api,
		message,
		type Candidate,
		type EnsembleDetail,
		type Instrument,
		type Plays,
		type WorkEntry
	} from '#lib/api/index.js';
	import { ensembleLogo } from '#lib/looks.js';
	import EnsembleLook from '#lib/components/EnsembleLook.svelte';
	import GuestLinks from '#lib/components/GuestLinks.svelte';
	import Look from '#lib/components/Look.svelte';
	import MemberRow from '#lib/components/MemberRow.svelte';
	import ProgrammeCard from '#lib/components/ProgrammeCard.svelte';
	import SingleParts from '#lib/components/SingleParts.svelte';
	import { isLocal, isStaff, readsLibrary, session } from '#lib/session.svelte.js';
	import { plural, t } from '#lib/i18n/index.svelte.js';
	import { confirm } from '#lib/dialog.svelte.js';
	import Select from '#lib/components/Select.svelte';

	const id = $derived(page.params.id ?? '');
	let detail = $state<EnsembleDetail | null>(null);
	let instruments = $state<Instrument[]>([]);
	let candidates = $state<Candidate[]>([]);
	let error = $state('');

	let editing = $state(false);
	let name = $state('');
	let description = $state('');

	let newMember = $state('');
	let search = $state('');
	let results = $state<WorkEntry[]>([]);

	const staff = $derived(isStaff());
	const ensemble = $derived(detail?.ensemble);
	const me = $derived(detail?.members.find((m) => m.account === session.status?.account.id));
	async function load() {
		const { data, error: failure } = await api.GET('/notenwart/api/v1/ensembles/{ensemble}', {
			params: { path: { ensemble: id } }
		});
		if (!data) return (error = message(failure));
		detail = data;
		if (!data.ensemble.manages || isLocal()) return;
		const answer = await api.GET('/notenwart/api/v1/ensembles/{ensemble}/candidates', {
			params: { path: { ensemble: id } }
		});
		candidates = answer.data ?? [];
	}

	$effect(() => {
		void id;
		load();
		api.GET('/notenwart/api/v1/instruments').then(({ data }) => (instruments = data ?? []));
	});

	// Library search for works to add, debounced.
	$effect(() => {
		const q = search.trim();
		if (!q) {
			results = [];
			return;
		}
		const timer = setTimeout(async () => {
			const { data } = await api.GET('/notenwart/api/v1/works', { params: { query: { q, limit: 50 } } });
			results = (data ?? []).filter((w) => !detail?.works.some((e) => e.id === w.id));
		}, 200);
		return () => clearTimeout(timer);
	});

	function startEditing() {
		if (!ensemble) return;
		name = ensemble.name;
		description = ensemble.description ?? '';
		editing = true;
	}

	async function saveDetails(event: SubmitEvent) {
		event.preventDefault();
		const { error: failure } = await api.PUT('/notenwart/api/v1/ensembles/{ensemble}', {
			params: { path: { ensemble: id } },
			body: { name, description: description || null }
		});
		if (failure) error = message(failure);
		else editing = false;
		await load();
	}

	async function remove() {
		if (
			!ensemble ||
			!(await confirm({
				title: isLocal()
					? t('Delete the ensemble “{name}”? Its works stay.', { name: ensemble.name })
					: t('Delete the ensemble “{name}”? Works and people stay.', { name: ensemble.name }),
				confirm: t('Delete'),
				danger: true
			}))
		)
			return;
		const { error: failure } = await api.DELETE('/notenwart/api/v1/ensembles/{ensemble}', {
			params: { path: { ensemble: id } }
		});
		if (failure) error = message(failure);
		else await goto(at('/ensembles'));
	}

	async function saveMember(account: string, leads: boolean, plays: Plays[]) {
		error = '';
		const { error: failure } = await api.PUT('/notenwart/api/v1/ensembles/{ensemble}/members/{account}', {
			params: { path: { ensemble: id, account } },
			body: { leads, plays }
		});
		if (failure) error = message(failure);
		await load();
	}

	async function removeMember(account: string, memberName: string) {
		if (
			!(await confirm({
				title: t('Remove {name} from this ensemble?', { name: memberName }),
				confirm: t('Remove'),
				danger: true
			}))
		)
			return;
		const { error: failure } = await api.DELETE('/notenwart/api/v1/ensembles/{ensemble}/members/{account}', {
			params: { path: { ensemble: id, account } }
		});
		if (failure) error = message(failure);
		await load();
	}

	async function addMember(event: SubmitEvent) {
		event.preventDefault();
		if (!newMember) return;
		await saveMember(newMember, false, []);
		newMember = '';
	}

	async function addWork(work: string) {
		const { error: failure } = await api.POST('/notenwart/api/v1/ensembles/{ensemble}/works', {
			params: { path: { ensemble: id } },
			body: { works: [work] }
		});
		if (failure) error = message(failure);
		search = '';
		await load();
	}

	async function removeWork(work: string) {
		const { error: failure } = await api.DELETE('/notenwart/api/v1/ensembles/{ensemble}/works/{work}', {
			params: { path: { ensemble: id, work } }
		});
		if (failure) error = message(failure);
		await load();
	}

	let programmeName = $state('');
	let programmeDate = $state('');
	async function addProgramme(event: SubmitEvent) {
		event.preventDefault();
		const { error: failure } = await api.POST('/notenwart/api/v1/ensembles/{ensemble}/programmes', {
			params: { path: { ensemble: id } },
			body: { name: programmeName, date: programmeDate }
		});
		if (failure) error = message(failure);
		else programmeName = programmeDate = '';
		await load();
	}

	function instrumentLabel(part: Plays) {
		const name = instruments.find((i) => i.id === part.instrument)?.name ?? '?';
		return part.number ? `${name} ${part.number}` : name;
	}
</script>

<p><a href={at('/ensembles')}>← {t('Ensembles')}</a></p>
{#if error}<p class="error">{error}</p>{/if}

{#if detail && ensemble}
	{#if editing}
		<form class="stack narrow" onsubmit={saveDetails}>
			<label>{t('Name')} <input bind:value={name} required maxlength="120" /></label>
			<label>{t('Description')} <input bind:value={description} /></label>
			<div class="row">
				<button class="primary">{t('Save')}</button>
				<button type="button" onclick={() => (editing = false)}>{t('Cancel')}</button>
				{#if staff}<button type="button" class="danger" onclick={remove}
						>{t('Delete ensemble')}</button
					>{/if}
			</div>
		</form>
		<EnsembleLook {ensemble} onchange={load} />
	{:else}
		<header class="title">
			<h1>
				<Look
					name={ensemble.name}
					url={ensembleLogo(ensemble)}
					symbol={ensemble.symbol}
					colour={ensemble.colour}
					size={44}
					square
				/>
				{ensemble.name}
			</h1>
			{#if ensemble.manages}<button onclick={startEditing}>{t('Edit')}</button>{/if}
		</header>
		{#if ensemble.description}<p class="muted">{ensemble.description}</p>{/if}
	{/if}

	{#if !ensemble.manages && me}
		<p>
			{t('You play:')}
			{me.plays.length
				? me.plays.map(instrumentLabel).join(', ')
				: t('nothing assigned yet – ask your leader.')}
		</p>
	{/if}

	<section>
		<h2>{t('Works')}</h2>
		{#if detail.works.length === 0}
			<p class="muted">{t('No works yet.')}</p>
		{:else}
			<ul class="works">
				{#each detail.works as work (work.id)}
					<li>
						{#if readsLibrary()}
							<a href={at(`/works/${work.id}`)}>{work.title}</a>
						{:else}
							{work.title}
						{/if}
						{#if work.composer}<span class="muted">· {work.composer}</span>{/if}
						{#if ensemble.manages}
							<button class="link danger" onclick={() => removeWork(work.id)}>{t('Remove')}</button>
						{/if}
					</li>
				{/each}
			</ul>
		{/if}
		{#if ensemble.manages && readsLibrary()}
			<div class="search">
				<input type="search" placeholder={t('Add a work from the library …')} bind:value={search} />
				{#if results.length}
					<ul class="results">
						{#each results as work (work.id)}
							<li>
								<button class="link" onclick={() => addWork(work.id)}>
									+ {work.title}{work.composer ? ` · ${work.composer}` : ''}
								</button>
								<span class="muted">{plural(work.parts, '{n} part', '{n} parts')}</span>
							</li>
						{/each}
					</ul>
				{/if}
			</div>
		{/if}
	</section>

	<section>
		<h2>{t('Programmes')}</h2>
		{#each detail.programmes as programme (programme.id)}
			<ProgrammeCard {programme} {detail} onchange={load} />
		{:else}
			<p class="muted">{t('No programmes yet.')}</p>
		{/each}
		{#if ensemble.manages}
			<form class="row add" onsubmit={addProgramme}>
				<input
					bind:value={programmeName}
					maxlength="120"
					placeholder={t('New programme, e.g. Spring concert')}
					aria-label={t('Name of the programme')}
				/>
				<input type="date" bind:value={programmeDate} aria-label={t('Date')} />
				<button disabled={!programmeName.trim()}>{t('Create')}</button>
			</form>
		{/if}
	</section>

	{#if ensemble.manages && !isLocal()}
		<section>
			<h2>{t('Members')}</h2>
			<table>
				<tbody>
					{#each detail.members as member (member.account)}
						<MemberRow
							{member}
							{instruments}
							{staff}
							onsave={(leads, plays) => saveMember(member.account, leads, plays)}
							onremove={() => removeMember(member.account, member.name)}
						/>
					{/each}
				</tbody>
			</table>
			<form class="row add" onsubmit={addMember}>
				<Select
					bind:value={newMember}
					label={t('Person to add')}
					placeholder={t('Add a person …')}
					options={candidates.map((c) => ({ value: c.account, label: c.name }))}
				/>
				<button disabled={!newMember}>{t('Add')}</button>
				{#if session.status?.library?.role === 'admin'}
					<a href={at('/people')}>{t('Add someone new')}</a>
				{/if}
			</form>
		</section>
		<SingleParts {detail} />
		<GuestLinks {detail} />
	{/if}
{:else if !error}
	<p class="muted">{t('Loading…')}</p>
{/if}

<style>
	.title {
		display: flex;
		flex-wrap: wrap;
		justify-content: space-between;
		align-items: start;
		gap: 1rem;
	}
	h1 {
		display: flex;
		align-items: center;
		gap: 0.75rem;
		margin: 0;
	}
	h2 {
		margin-top: 2rem;
		font-size: 1.2rem;
	}
	.row {
		display: flex;
		flex-wrap: wrap;
		gap: 0.5rem;
		align-items: center;
	}
	.add {
		margin-top: 0.75rem;
	}
	.works,
	.results {
		list-style: none;
		padding: 0;
		margin: 0;
	}
	.works li {
		display: flex;
		gap: 0.5rem;
		align-items: baseline;
		padding: 0.4rem 0;
		border-bottom: 1px solid var(--line);
	}
	.works li button {
		margin-left: auto;
	}
	.search {
		margin-top: 0.75rem;
	}
	.search input {
		width: 100%;
		max-width: 30rem;
	}
	.results li {
		display: flex;
		gap: 0.75rem;
		padding: 0.3rem 0;
	}
	table {
		width: 100%;
		border-collapse: collapse;
	}
</style>
