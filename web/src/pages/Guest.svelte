<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- What a guest link shows. Nobody is signed in: what is behind the # of the address opens it. -->
<script lang="ts">
	import { api, API, message, type GuestView } from '#lib/api/index.js';
	import Viewer from '#lib/components/Viewer.svelte';
	import { formatDate } from '#lib/dates.js';
	import { save } from '#lib/download.js';
	import { plural, t } from '#lib/i18n/index.svelte.js';
	import { Pdf } from '@kernoid/pdf';
	import { page } from '#lib/router.svelte.js';

	type Shown = GuestView['parts'][number];

	const secret = $derived(page.url.hash.slice(1));
	let guest = $state.raw<GuestView | null>(null);
	let opened = $state.raw<{ part: Shown; pdf: Pdf; atEnd: boolean } | null>(null);
	/** What is being fetched. */
	let busy = $state('');
	let error = $state('');

	const works = $derived.by(() => {
		const found: { title: string; by: string; parts: Shown[] }[] = [];
		for (const part of guest?.parts ?? []) {
			const by = [part.composer, part.arranger].filter(Boolean).join(' · ');
			const last = found.at(-1);
			if (last && last.title === part.title && last.by === by) last.parts.push(part);
			else found.push({ title: part.title, by, parts: [part] });
		}
		return found;
	});

	$effect(() => {
		const link = secret;
		let over = false;
		guest = null;
		error = '';
		api
			.GET('/notenwart/api/v1/guest', { params: { header: { 'notenwart-guest-link': link } } })
			.then(({ data, error: failure }) => {
				if (over) return;
				if (data) guest = data;
				else error = message(failure);
			})
			.catch(() => {
				if (!over) error = t('The server does not answer.');
			});
		return () => {
			over = true;
			close();
		};
	});

	async function file(part: Shown): Promise<ArrayBuffer | null> {
		busy = part.id;
		error = '';
		try {
			const headers = { 'notenwart-guest-link': secret };
			const response = await fetch(`${API}/guest/parts/${part.id}/file`, { headers });
			if (response.ok) return await response.arrayBuffer();
			error = message(await response.json().catch(() => null));
		} catch {
			error = t('The server does not answer.');
		} finally {
			busy = '';
		}
		return null;
	}

	async function open(part: Shown, atEnd = false) {
		const link = secret;
		const bytes = await file(part);
		if (!bytes) return;
		try {
			const pdf = await Pdf.open(bytes);
			if (link !== secret) return pdf.close();
			opened?.pdf.close();
			opened = { part, pdf, atEnd };
		} catch {
			error = t('This PDF cannot be shown.');
		}
	}

	async function keep(part: Shown) {
		const bytes = await file(part);
		if (bytes) save(`${part.title} – ${part.label}.pdf`.replace(/[/\\]/g, '-'), new Blob([bytes], { type: 'application/pdf' }));
	}

	function close() {
		if (document.fullscreenElement) void document.exitFullscreen();
		opened?.pdf.close();
		opened = null;
	}

	function neighbour(away: 1 | -1) {
		const parts = guest?.parts ?? [];
		const here = parts.findIndex((part) => part.id === opened?.part.id);
		const there = here < 0 ? undefined : parts[here + away];
		if (!there) return null;
		const label = there.title === opened?.part.title ? there.label : there.title;
		return { label, go: () => void open(there, away < 0) };
	}
</script>

<svelte:head>
	<title>{guest ? `${guest.ensemble} – notenwart` : 'notenwart'}</title>
	<meta name="robots" content="noindex" />
</svelte:head>

{#if opened}
	{#key opened}
		<Viewer
			pdf={opened.pdf}
			title={opened.part.title}
			subtitle={opened.part.label}
			atEnd={opened.atEnd}
			previous={neighbour(-1)}
			next={neighbour(1)}
			onclose={close}
		/>
	{/key}
{/if}
{#if guest}
	<h1>{t('Parts for {name}', { name: guest.name })}</h1>
	<p class="muted">
		{guest.ensemble} · {t('This link works until {day}.', { day: formatDate(guest.expires_on) })}
	</p>
	{#each works as work (work.parts[0]?.id)}
		<section>
			<h2>{work.title}</h2>
			{#if work.by}<p class="muted">{work.by}</p>{/if}
			<ul>
				{#each work.parts as part (part.id)}
					<li>
						<span>{part.label} <span class="muted">· {plural(part.pages, '{n} page', '{n} pages')}</span></span>
						<span class="actions">
							<button class="primary" disabled={!!busy} onclick={() => open(part)}>{t('Open')}</button>
							<button disabled={!!busy} onclick={() => keep(part)}>{t('Save as PDF')}</button>
						</span>
					</li>
				{/each}
			</ul>
		</section>
	{:else}
		<p>{t('This link shows nothing any more. Ask whoever gave it to you.')}</p>
	{/each}
{:else if !error}
	<p class="muted">{t('Loading…')}</p>
{/if}
{#if error}<p class="error" role="alert">{error}</p>{/if}

<style>
	h2 {
		margin: 1.5rem 0 0;
		font-size: 1.2rem;
	}
	section p {
		margin: 0;
	}
	ul {
		list-style: none;
		margin: 0.25rem 0 0;
		padding: 0;
	}
	li {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: 0.5rem 1rem;
		padding: 0.5rem 0;
		border-bottom: 1px solid var(--line);
	}
	.actions {
		display: flex;
		gap: 0.5rem;
	}
</style>
