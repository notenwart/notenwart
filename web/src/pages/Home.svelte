<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The music of whoever is signed in: their ensembles with the parts they play from. -->
<script lang="ts">
	import { api, API, message, type Ensemble, type Loan, type MyEnsemble, type Programme } from '#lib/api/index.js';
	import { formatDate, today } from '#lib/dates.js';
	import { lent, overdue } from '#lib/loans.js';
	import { played } from '#lib/programmes.js';
	import { ensembleLogo } from '#lib/looks.js';
	import Look from '#lib/components/Look.svelte';
	import Icon from '#lib/components/Icon.svelte';
	import { at } from '#lib/router.svelte.js';
	import { notify } from '#lib/dialog.svelte.js';
	import { plural, t } from '#lib/i18n/index.svelte.js';
	import * as kept from '#lib/kept.js';
	import { open } from '#lib/setup.js';
	import { by, choose, offline } from '#lib/offline.svelte.js';
	import { isLocal, isStaff, readsLibrary, roleNames, session } from '#lib/session.svelte.js';

	const library = $derived(session.status?.library);
	let music = $state<MyEnsemble[] | null>(null);
	let others = $state<Ensemble[]>([]);
	let error = $state('');
	let loans = $state.raw<Loan[]>([]);
	/** For admins: the steps of setting up still open. */
	let left = $state(0);

	$effect(() => {
		if (library) load(isStaff());
	});

	async function load(staff: boolean) {
		if (session.offline) {
			music = (await kept.note('music').catch(() => undefined)) ?? [];
			here = new Set((await kept.parts().catch(() => [])).map(({ id }) => id));
			return;
		}
		try {
			const { data, error: failure } = await api.GET('/notenwart/api/v1/music');
			if (!data) return (error = message(failure));
			[music, error] = [data, ''];
			loans = (await api.GET('/notenwart/api/v1/music/loans')).data ?? [];
			if (!staff) return;
			if (library?.role === 'admin' && !isLocal()) {
				left = open((await api.GET('/notenwart/api/v1/system')).data?.steps ?? []).length;
			}
			const all = await api.GET('/notenwart/api/v1/ensembles');
			others = (all.data ?? []).filter((one) => !data.some((mine) => mine.ensemble.id === one.id));
		} catch {
			error = t('The server does not answer.');
		}
	}

	/** The concerts to come someone plays at, with what they play there. */
	function upcoming(programmes: Programme[], works: MyEnsemble['works']) {
		const now = today();
		return programmes
			.filter(({ date }) => !date || date >= now)
			.map((programme) => ({ programme, played: played(programme, works) }))
			.filter(({ played }) => played.length);
	}

	/** The parts on this device: without a connection only they open. */
	let here = $state.raw(new Set<string>());
	let busy = $state(false);

	async function keep(ensemble: string, on: boolean) {
		if (!session.status || !music) return;
		busy = true;
		await choose(ensemble, on, session.status, music).catch(() =>
			notify(t('This browser keeps nothing on the device – in a private window, for example.'), 'error')
		);
		busy = false;
	}
</script>

{#if library}
	<h1>{t('My music')}</h1>
	<p class="muted">{library.name}{isLocal() ? '' : ` · ${t(roleNames[library.role])}`}</p>
	{#if error}
		<p class="error">{error}</p>
	{:else if music === null}
		<p class="muted">{t('Loading…')}</p>
	{:else}
		{#if offline.progress}
			<p role="status">
				{t('Keeping parts on this device: {done} of {total}', offline.progress)}
				<progress value={offline.progress.done} max={offline.progress.total}></progress>
			</p>
		{:else if offline.failed && !session.offline}
			<p class="error">{t('Not every part could be fetched yet. The rest comes the next time you open notenwart.')}</p>
		{/if}
		{#if left}
			<p>
				{plural(left, '{n} step of setting up is still open.', '{n} steps of setting up are still open.')}
				<a href={at('/system')}>{t('Continue setting up')}</a>
			</p>
		{/if}
		{#if loans.length}
			<section>
				<h2>{t('Borrowed from the archive')}</h2>
				<ul>
					{#each loans as loan (loan.id)}
						<li>
							<strong>{loan.title}</strong> – {lent(loan)}
							{#if loan.due_on}
								<span class={overdue(loan) ? 'error' : 'muted'}
									>· {t('please return by {date}', { date: formatDate(loan.due_on) })}</span
								>
							{/if}
						</li>
					{/each}
				</ul>
			</section>
		{/if}
		{#each music as { ensemble, works, programmes } (ensemble.id)}
			<section>
				<h2>
					<a class="named" href={at(`/ensembles/${ensemble.id}`)}>
						<Look
							name={ensemble.name}
							url={session.offline ? null : ensembleLogo(ensemble)}
							symbol={ensemble.symbol}
							colour={ensemble.colour}
							size={32}
							square
						/>
						{ensemble.name}
					</a>
				</h2>
				{#if works.length && !session.offline && !isLocal()}
					<label class="keep">
						<input
							type="checkbox"
							checked={offline.ensembles.includes(ensemble.id)}
							disabled={busy}
							onchange={(event) => keep(ensemble.id, event.currentTarget.checked)}
						/>
						{t('Keep on this device, to play without a connection')}
					</label>
				{/if}
				{#each upcoming(programmes, works) as { programme, played } (programme.id)}
					<h3 class="programme">
						{programme.name}
						{#if programme.date}<span class="muted">{formatDate(programme.date)}</span>{/if}
					</h3>
					{@render list(ensemble.id, played, programme.id)}
				{/each}
				{#if works.length}
					{#if upcoming(programmes, works).length}<h3 class="programme">{t('All works')}</h3>{/if}
					{@render list(ensemble.id, works, null)}
				{:else}
					<p class="muted">
						{ensemble.works
							? isLocal()
								? t('None of its works has parts yet.')
								: t('None of its works has a part for you yet. Who leads the ensemble says what you play.')
							: t('No works yet.')}
					</p>
				{/if}
			</section>
		{:else}
			<p class="muted">{isLocal() ? t('No ensembles yet.') : t('You are not in an ensemble yet.')}</p>
		{/each}
		{#if others.length}
			<h2>{music.length ? t('Other ensembles') : t('Ensembles')}</h2>
			<ul>
				{#each others as ensemble (ensemble.id)}
					<li>
						<a href={at(`/ensembles/${ensemble.id}`)}>{ensemble.name}</a>
						<span class="muted">{plural(ensemble.members, '{n} member', '{n} members')}</span>
					</li>
				{/each}
			</ul>
		{/if}
	{/if}
	{#if readsLibrary()}
		<p><a class="button" href={at('/works')}>{t('To the library')}</a></p>
	{/if}
{:else if session.status?.set_up}
	<h1>{t('Welcome, {name}', { name: session.status.account.name })}</h1>
	<p>{t('You are not in the library of your organisation. Ask one of its admins to add you.')}</p>
{:else}
	<h1>{t('Welcome')}</h1>
	<p>{t('Your organisation has no library yet. One of its administrators sets it up by signing in here.')}</p>
{/if}

{#snippet list(ensemble: string, works: MyEnsemble['works'], programme: string | null)}
	{#each works as work (work.id)}
		<article>
			<h3>
				{work.title}
				{#if by(work)}<span class="muted">{by(work)}</span>{/if}
			</h3>
			<ul class="parts">
				{#each work.parts as part (part.id)}
					<li>
						{#if session.offline && !here.has(part.id)}
							<span class="away" title={t('Not kept on this device')}>{part.label}</span>
						{:else}
							<a href="{at(`/view/${part.id}`)}?ensemble={ensemble}{programme ? `&programme=${programme}` : ''}">
								{part.label}
								<span class="muted">{plural(part.pages, '{n} page', '{n} pages')}</span>
							</a>
						{/if}
						{#if !session.offline}
							<a
								class="save"
								href="{API}/parts/{part.id}/file?download=true"
								aria-label={t('Download {name}', { name: `${work.title} – ${part.label}` })}
							>
								<Icon name="download" />
							</a>
						{/if}
					</li>
				{/each}
			</ul>
		</article>
	{/each}
{/snippet}

<style>
	.named {
		display: inline-flex;
		align-items: center;
		gap: 0.6rem;
	}
	h2 {
		margin-top: 2rem;
		font-size: 1.2rem;
	}
	.keep {
		display: flex;
		align-items: center;
		gap: 0.5rem;
		min-height: 2.75rem;
		width: fit-content;
	}
	h2 a {
		color: inherit;
	}
	article {
		padding: 0.6rem 0;
		border-bottom: 1px solid var(--line);
	}
	h3 {
		margin: 0 0 0.4rem;
		font-size: 1rem;
	}
	h3.programme {
		margin: 1.25rem 0 0.25rem;
		font-size: 1.1rem;
	}
	h3 .muted {
		font-weight: normal;
		margin-left: 0.4rem;
	}
	.parts {
		list-style: none;
		margin: 0;
		padding: 0;
		display: flex;
		flex-wrap: wrap;
		gap: 0.5rem;
	}
	.parts li {
		display: flex;
		align-items: stretch;
		background: var(--surface);
		border: 1px solid var(--line);
		border-radius: var(--radius);
	}
	/* Large enough for a thumb. */
	.parts a,
	.away {
		display: flex;
		align-items: center;
		gap: 0.5rem;
		min-height: 2.75rem;
		padding: 0 0.75rem;
	}
	.away {
		color: var(--muted);
	}
	.save {
		border-left: 1px solid var(--line);
	}
</style>
