<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- One part in the viewer: from this device if it is kept here as it is now, else from the server. -->
<script lang="ts">
	import { api, API, message, type MyEnsemble, type Recording } from '#lib/api/index.js';
	import Viewer from '#lib/components/Viewer.svelte';
	import { t } from '#lib/i18n/index.svelte.js';
	import { Markings } from '#lib/markings.svelte.js';
	import * as kept from '#lib/kept.js';
	import { by, forget } from '#lib/offline.svelte.js';
	import { Pdf } from '@kernoid/pdf';
	import { played } from '#lib/programmes.js';
	import { forPart } from '#lib/recordings.js';
	import { at, goto, page } from '#lib/router.svelte.js';

	interface Opened {
		pdf: Pdf;
		markings: Markings;
		printed?: string;
		recordings?: Recording[];
		title: string;
		subtitle: string;
	}

	const id = $derived(page.params.id ?? '');
	const ensemble = $derived(page.url.searchParams.get('ensemble'));
	const programme = $derived(page.url.searchParams.get('programme'));
	let opened = $state.raw<Opened | null>(null);
	let error = $state('');

	$effect(() => {
		const part = id;
		let over = false;
		opened = null;
		error = '';
		open(part)
			.then((now) => {
				if (over) now.pdf.close();
				else opened = now;
			})
			.catch((failure: unknown) => {
				if (!over) error = failure instanceof Refused ? failure.message : t('This PDF cannot be shown.');
			});
		return () => {
			over = true;
			opened?.pdf.close();
		};
	});

	/** With what to tell people. */
	class Refused extends Error {}

	async function open(part: string): Promise<Opened> {
		const here = await kept.part(part).catch(() => undefined);
		const asked = await api
			.GET('/notenwart/api/v1/parts/{part}', { params: { path: { part } } })
			.catch(() => null);
		if (!asked || asked.response.status >= 500) {
			if (!here) throw new Refused(t('The server does not answer, and this part is not kept on this device.'));
			return show(part, await fromDevice(part), here.title, [here.label, here.by]);
		}
		const { data, error: failure } = asked;
		if (!data) {
			// Not theirs any more: then not on their device either.
			if (here) await forget(part);
			throw new Refused(message(failure));
		}
		const file = here?.updated_at === data.updated_at ? await fromDevice(part) : await fromServer(part);
		const path = { work: data.work };
		const [shown, heard] = await Promise.all([
			show(part, file, data.title, [data.label, by(data)]),
			api.GET('/notenwart/api/v1/works/{work}/recordings', { params: { path } }).catch(() => null)
		]);
		return { ...shown, printed: `${API}/parts/${part}/marked`, recordings: forPart(heard?.data ?? [], part) };
	}

	async function fromDevice(part: string): Promise<ArrayBuffer> {
		return (await kept.file(part)) ?? fromServer(part);
	}

	async function fromServer(part: string): Promise<ArrayBuffer> {
		const response = await fetch(`${API}/parts/${part}/file`).catch(() => null);
		if (!response) throw new Refused(t('The server does not answer.'));
		if (!response.ok) throw new Refused(message(await response.json().catch(() => null)));
		return response.arrayBuffer();
	}

	async function show(part: string, file: ArrayBuffer, title: string, about: string[]): Promise<Opened> {
		const [pdf, markings] = await Promise.all([Pdf.open(file), Markings.open(part)]);
		return { pdf, markings, title, subtitle: about.filter(Boolean).join(' · ') };
	}

	// Coming from an ensemble, its next piece follows the last page; from a concert, the next played there.
	interface Entry {
		id: string;
		label: string;
		work: string;
		title: string;
	}
	let order = $state.raw<Entry[]>([]);
	$effect(() => {
		const [wanted, concert] = [ensemble, programme];
		if (!wanted) return;
		let over = false;
		const list = (music: MyEnsemble[] | undefined) => {
			if (over) return;
			const mine = music?.find((one) => one.ensemble.id === wanted);
			const at = mine?.programmes.find((one) => one.id === concert);
			const works = (mine && at ? played(at, mine.works) : mine?.works) ?? [];
			order = works.flatMap((work) =>
				work.parts.map(({ id, label }) => ({ id, label, work: work.id, title: work.title }))
			);
		};
		api
			.GET('/notenwart/api/v1/music')
			.then(({ data }) => (data ? list(data) : kept.note('music').then(list)))
			.catch(() => kept.note('music').then(list))
			.catch(() => {});
		return () => (over = true);
	});
	const position = $derived(order.findIndex((entry) => entry.id === id));

	function neighbour(away: 1 | -1) {
		const [here, there] = [order[position], order[position + away]];
		if (!here || !there) return null;
		const query = `?ensemble=${ensemble}${programme ? `&programme=${programme}` : ''}${away < 0 ? '&end' : ''}`;
		return {
			label: there.work === here.work ? there.label : there.title,
			go: () => void goto(at(`/view/${there.id}`) + query, { replaceState: true })
		};
	}

	function close() {
		if (document.fullscreenElement) void document.exitFullscreen();
		// Opened by its address there is nothing to go back to.
		if (history.state?.index > 0) history.back();
		else void goto(at('/'));
	}
</script>

<svelte:head>
	<title>{opened ? `${opened.title} – notenwart` : 'notenwart'}</title>
</svelte:head>

{#if opened}
	{#key opened}
		<Viewer
			{...opened}
			atEnd={page.url.searchParams.has('end')}
			previous={neighbour(-1)}
			next={neighbour(1)}
			onclose={close}
		/>
	{/key}
{:else if error}
	<p class="error">{error}</p>
	<p><a href={at('/')}>{t('Back to my music')}</a></p>
{:else}
	<p class="muted">{t('Opening…')}</p>
{/if}
