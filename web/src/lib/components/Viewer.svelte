<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- A part to play from, over everything else: tap, swipe, a key or a pedal turns, two fingers zoom. -->
<script lang="ts">
	import { onMount, untrack } from 'svelte';
	import { SvelteMap, SvelteSet } from 'svelte/reactivity';
	import type { Recording, Stroke } from '#lib/api/index.js';
	import { t } from '#lib/i18n/index.svelte.js';
	import type { Markings } from '#lib/markings.svelte.js';
	import { PdfError, type Pdf } from '@kernoid/pdf';
	import { hit, pens, thin, toPage, widths, type Pages, type Point, type Tool } from '#lib/strokes.js';
	import {
		clampStep,
		defaultMode,
		describe,
		keyAction,
		layout,
		moved,
		neighbours,
		readingPage,
		stepCount,
		stepForPage,
		tapAction,
		unzoomed,
		zoomed,
		type Mode,
		type Zoom
	} from '#lib/viewer.js';
	import AudioPlayer from './AudioPlayer.svelte';
	import Icon from './Icon.svelte';
	import Sheet, { type Detail } from './Sheet.svelte';
	import WritingTools from './WritingTools.svelte';

	interface Neighbour {
		label: string;
		go: () => void;
	}
	interface Props {
		pdf: Pdf;
		title: string;
		subtitle: string;
		/** Begin at the last page: coming back from the next piece. */
		atEnd?: boolean;
		previous?: Neighbour | null;
		next?: Neighbour | null;
		/** What is written on it; without, nobody writes. */
		markings?: Markings;
		/** Where the PDF with the markings is. */
		printed?: string;
		/** Of the work, to play along. */
		recordings?: Recording[];
		onclose: () => void;
	}
	let { pdf, title, subtitle, markings, printed, recordings = [], atEnd = false, previous = null, next = null, onclose }: Props = $props();

	const MODE = 'notenwart.viewer.mode';
	/** Around a page, in pixels. */
	const EDGE = 8;
	/** How many drawn pages are kept: those of this position, the last and the next two, two side by side. */
	const KEPT = 10;

	function chosenMode(): Mode {
		const chosen = localStorage.getItem(MODE);
		return chosen === 'single' || chosen === 'half' || chosen === 'double'
			? chosen
			: defaultMode(innerWidth, innerHeight);
	}

	const pages = $derived(pdf.sizes.length);
	let mode = $state(chosenMode());
	let step = $state(untrack(() => (atEnd ? stepCount(mode, pdf.sizes.length) - 1 : 0)));
	let width = $state(0);
	let height = $state(0);
	let density = $state(Math.min(3, devicePixelRatio));
	let controls = $state(true);
	let zoom = $state<Zoom>(unzoomed);
	let stage: HTMLDivElement;
	let viewer: HTMLDivElement;

	const shown = $derived(layout(mode, step, pages));
	const visible = $derived(
		shown.kind === 'single'
			? [shown.page]
			: shown.kind === 'split'
				? [shown.bottom, shown.top]
				: [shown.left, ...(shown.right ? [shown.right] : [])]
	);

	/** A page (from 1) as large as it fits: pixels for a point, width and height. */
	function fit(page: number) {
		const [wide, high] = pdf.sizes[page - 1] ?? [1, 1];
		const room = mode === 'double' ? (width - EDGE) / 2 - EDGE : width - 2 * EDGE;
		const scale = Math.max(1, Math.min(room / wide, (height - 2 * EDGE) / high) * 1000) / 1000;
		return { scale, width: wide * scale, height: high * scale };
	}

	// Drawn pages by page and size, the one used last at the end.
	const drawn = new SvelteMap<string, ImageBitmap>();
	const broken = new SvelteSet<number>();
	const asked = new Set<string>();
	let details = $state.raw<Record<number, Detail>>({});

	const key = (page: number) => `${page} ${Math.round(fit(page).width * density)}`;

	function draw(page: number, ahead: boolean) {
		const name = key(page);
		if (drawn.has(name) || asked.has(name) || broken.has(page)) return;
		asked.add(name);
		const size = fit(page);
		const region = {
			page: page - 1,
			scale: size.scale * density,
			x: 0,
			y: 0,
			width: Math.max(1, Math.round(size.width * density)),
			height: Math.max(1, Math.round(size.height * density))
		};
		pdf
			.draw(region, ahead)
			.then(({ bitmap }) => {
				drawn.set(name, bitmap);
				const needed = new Set([...visible, ...neighbours(mode, step, pages)].map(key));
				for (const [old, picture] of drawn) {
					if (drawn.size <= KEPT) break;
					if (needed.has(old)) continue;
					drawn.delete(old);
					picture.close();
				}
			})
			.catch((error) => {
				if (!(error instanceof PdfError && error.reason === 'closed')) broken.add(page);
			})
			.finally(() => asked.delete(name));
	}

	$effect(() => {
		if (!width || !height) return;
		const [now, soon] = [visible, neighbours(mode, step, pages)];
		void density;
		untrack(() => {
			now.forEach((page) => draw(page, false));
			soon.forEach((page) => draw(page, true));
		});
	});

	// Zoomed in, what is seen is drawn again as sharp as the screen is, once the fingers rest.
	$effect(() => {
		const [near, now] = [zoom, visible];
		void [width, height, density];
		if (near.factor === 1) {
			details = {};
			return;
		}
		let over = false;
		const timer = setTimeout(() => {
			for (const page of now) sharpen(page, near.factor, () => over);
		}, 150);
		return () => {
			over = true;
			clearTimeout(timer);
		};
	});

	async function sharpen(page: number, factor: number, over: () => boolean) {
		const sheet = stage.querySelector(`[data-page="${page}"]`)?.getBoundingClientRect();
		if (!sheet) return;
		const all = stage.getBoundingClientRect();
		const [left, top] = [Math.max(sheet.left, all.left), Math.max(sheet.top, all.top)];
		const [right, bottom] = [Math.min(sheet.right, all.right), Math.min(sheet.bottom, all.bottom)];
		if (right - left < 1 || bottom - top < 1) return;
		const region = {
			page: page - 1,
			scale: fit(page).scale * factor * density,
			x: Math.round((left - sheet.left) * density),
			y: Math.round((top - sheet.top) * density),
			width: Math.round((right - left) * density),
			height: Math.round((bottom - top) * density)
		};
		const bitmap = await pdf.draw(region).then((drawn) => drawn.bitmap, () => null);
		if (!bitmap || over()) return bitmap?.close();
		const [wide, high] = [sheet.width * density, sheet.height * density];
		const place = { left: region.x / wide, top: region.y / high, width: region.width / wide, height: region.height / high };
		details = { ...details, [page]: { bitmap, ...place } };
	}

	function to(position: number) {
		step = position;
		details = {};
		// The next page begins at its top.
		zoom = moved({ ...zoom, y: 0 }, 0, 0, width, height);
	}

	function turn(way: 'next' | 'prev') {
		if (way === 'next') {
			if (step < stepCount(mode, pages) - 1) to(step + 1);
			else next?.go();
		} else if (step > 0) to(step - 1);
		else previous?.go();
	}

	function lay(chosen: Mode) {
		const page = readingPage(shown);
		mode = chosen;
		zoom = unzoomed;
		to(clampStep(chosen, stepForPage(chosen, page, pages), pages));
	}

	function setMode(chosen: Mode) {
		lay(chosen);
		localStorage.setItem(MODE, chosen);
	}

	// The controls go away by themselves; a tap in the middle brings them back.
	let hiding: ReturnType<typeof setTimeout> | undefined;
	function show(on: boolean) {
		controls = on;
		clearTimeout(hiding);
		if (on) hiding = setTimeout(() => (controls = viewer.querySelector('.bar :focus-visible') !== null), 4000);
	}

	function onkeydown(event: KeyboardEvent) {
		if (tool && (event.metaKey || event.ctrlKey) && event.key === 'z') {
			event.preventDefault();
			return undo();
		}
		if (event.metaKey || event.ctrlKey || event.altKey) return;
		if (event.target instanceof HTMLSelectElement || event.target instanceof HTMLInputElement) return;
		// A pedal turns pages wherever the focus is; a focused button keeps the keys that press it.
		const press = event.key === 'Enter' || event.key === ' ';
		if (press && event.target instanceof HTMLButtonElement) return;
		if (event.key === 'Tab') return show(true);
		if (event.key === 'Escape' && tool) return writing(false);
		if (event.key === 'Escape' && !document.fullscreenElement) return onclose();
		const middle = { x: width / 2, y: height / 2 };
		if (event.key === '+' || event.key === '-')
			return (zoom = zoomed(zoom, event.key === '+' ? 1.5 : 1 / 1.5, middle, width, height));
		if (event.key === '0') return (zoom = unzoomed);
		const way = keyAction(event.key);
		if (!way) return;
		event.preventDefault();
		if (!event.repeat) turn(way);
	}

	// Writing: one finger or a pen draws, two fingers still zoom and move.
	let tool = $state.raw<Tool | null>(null);
	let target = $state<string | null>(null);
	let shared = $state(true);
	let line = $state.raw<{ page: number; points: Point[] } | null>(null);
	let undone = $state.raw<{ target: string | null; page: number; before: Stroke[]; after: Stroke[] }[]>([]);
	/** The finger or pen that writes. */
	let writes: number | null = null;
	/** Whoever has a pen rests their hand on the screen. */
	let penned = false;
	let back: Mode | null = null;

	let playing = $state(false);
	/** How high what is always seen below the page is. */
	let foot = $state(0);

	const layers = $derived(markings?.layers ?? []);
	const editable = $derived(layers.filter((layer) => layer.ensemble && layer.edits));
	const hasShared = $derived(layers.some((layer) => layer.ensemble && Object.keys(layer.pages).length));
	const written = $derived(layers.find((layer) => (layer.ensemble ?? null) === target)?.pages ?? {});

	/** What is written on a page, one's own on top. */
	function strokes(page: number): Stroke[] {
		const seen = layers.filter((layer) => !layer.ensemble || shared || (tool && layer.ensemble === target));
		const all = seen.toReversed().flatMap((layer) => layer.pages[page] ?? []);
		return line?.page === page && tool && tool !== 'eraser' ? [...all, stroke(tool, line.points)] : all;
	}
	const stroke = (pen: Exclude<Tool, 'eraser'>, points: Point[]): Stroke => ({ ...pen, width: widths[pen.tool], points });

	function write(page: number, after: Stroke[]) {
		undone = [...undone, { target, page, before: written[page] ?? [], after }];
		markings?.write(target, { ...written, [page]: after } satisfies Pages);
	}

	/** Takes back what was done last, and only that: strokes that came from elsewhere since stay. */
	function undo() {
		const last = undone.at(-1);
		if (!last) return;
		undone = undone.slice(0, -1);
		target = last.target;
		const now = written[last.page] ?? [];
		const [was, is] = [last.before, last.after].map((strokes) => new Set(strokes.map((one) => JSON.stringify(one))));
		const kept = now.filter((one) => was?.has(JSON.stringify(one)) || !is?.has(JSON.stringify(one)));
		const there = new Set(now.map((one) => JSON.stringify(one)));
		const again = last.before.filter((one) => !is?.has(JSON.stringify(one)) && !there.has(JSON.stringify(one)));
		markings?.write(last.target, { ...written, [last.page]: [...kept, ...again] });
	}

	function writing(on: boolean) {
		tool = on ? (pens[0] ?? null) : null;
		if (!on) markings?.flush();
		line = null;
		writes = null;
		if (on && mode === 'half') {
			// Of a half page one would not know where one writes.
			back = mode;
			lay('single');
		} else if (!on && back) {
			lay(back);
			back = null;
		}
		show(true);
	}

	/** Where on which page. */
	function paper(event: PointerEvent, page?: number): { page: number; at: Point; aspect: number } | null {
		const sheets = [...stage.querySelectorAll<HTMLElement>('[data-page]')];
		for (const sheet of sheets) {
			const { left, top, right, bottom, width, height } = sheet.getBoundingClientRect();
			const { clientX: x, clientY: y } = event;
			const number = Number(sheet.dataset.page);
			if (page ? page !== number : x < left || x > right || y < top || y > bottom) continue;
			return { page: number, at: toPage(x - left, y - top, width, height), aspect: height / width };
		}
		return null;
	}

	function draws(event: PointerEvent, begins: boolean) {
		const on = paper(event, begins ? undefined : line?.page);
		if (!on || !tool) return;
		if (tool === 'eraser') {
			const there = written[on.page] ?? [];
			const index = hit(there, on.at, on.aspect);
			if (index >= 0) write(on.page, there.toSpliced(index, 1));
		} else if (begins) line = { page: on.page, points: [on.at] };
		else if (line) {
			// Between two events a pen is in more places; some browsers name none at all.
			const all = event.getCoalescedEvents?.() ?? [];
			const points = (all.length ? all : [event]).map((one) => paper(one, on.page)?.at ?? on.at);
			line = { ...line, points: [...line.points, ...points] };
		}
	}

	/** Where each finger is, and where the only one began. */
	const fingers = new Map<number, { x: number; y: number }>();
	let began: { x: number; y: number } | null = null;

	function place(event: MouseEvent) {
		const all = stage.getBoundingClientRect();
		return { x: event.clientX - all.left, y: event.clientY - all.top };
	}
	function onpointerdown(event: PointerEvent) {
		if (event.button !== 0) return;
		stage.setPointerCapture(event.pointerId);
		fingers.set(event.pointerId, place(event));
		began = fingers.size === 1 ? place(event) : null;
		if (!tool) return;
		penned ||= event.pointerType === 'pen';
		writes = fingers.size === 1 && !(penned && event.pointerType === 'touch') ? event.pointerId : null;
		line = null;
		if (writes !== null) draws(event, true);
	}
	function onpointermove(event: PointerEvent) {
		const before = fingers.get(event.pointerId);
		if (!before) return;
		const now = place(event);
		fingers.set(event.pointerId, now);
		if (writes === event.pointerId) return draws(event, false);
		const other = [...fingers].find(([id]) => id !== event.pointerId)?.[1];
		if (other) {
			const apart = (at: { x: number; y: number }) => Math.max(10, Math.hypot(at.x - other.x, at.y - other.y));
			const middle = { x: (now.x + other.x) / 2, y: (now.y + other.y) / 2 };
			const nearer = zoomed(zoom, apart(now) / apart(before), middle, width, height);
			zoom = moved(nearer, (now.x - before.x) / 2, (now.y - before.y) / 2, width, height);
		} else if (zoom.factor > 1) zoom = moved(zoom, now.x - before.x, now.y - before.y, width, height);
	}
	function onpointerup(event: PointerEvent) {
		if (!fingers.delete(event.pointerId) || !began) return;
		if (tool) {
			if (writes === event.pointerId && line && tool !== 'eraser')
				write(line.page, [...(written[line.page] ?? []), stroke(tool, thin(line.points))]);
			line = null;
			writes = null;
			return;
		}
		const now = place(event);
		const [dx, dy] = [now.x - began.x, now.y - began.y];
		began = null;
		if (Math.hypot(dx, dy) <= 10) {
			const way = tapAction(now.x, width);
			if (way === 'controls') show(!controls);
			else turn(way);
		} else if (zoom.factor === 1 && Math.abs(dx) > 40 && Math.abs(dx) > Math.abs(dy)) turn(dx < 0 ? 'next' : 'prev');
	}
	function onpointercancel(event: PointerEvent) {
		fingers.delete(event.pointerId);
		began = null;
		line = null;
		writes = null;
	}
	function onwheel(event: WheelEvent) {
		event.preventDefault();
		// Two fingers on a trackpad moving apart arrive as a wheel with ctrl.
		zoom = event.ctrlKey
			? zoomed(zoom, Math.exp(-event.deltaY / 100), place(event), width, height)
			: moved(zoom, -event.deltaX, -event.deltaY, width, height);
	}

	let fullscreen = $state(false);
	onMount(() => {
		show(true);
		viewer.focus();
		// Not passive, or the browser zooms itself.
		stage.addEventListener('wheel', onwheel, { passive: false });
		// The screen stays on while one plays.
		let lock: WakeLockSentinel | undefined;
		let gone = false;
		const wake = async () => {
			if (document.visibilityState !== 'visible') return;
			const held = await navigator.wakeLock?.request('screen').catch(() => undefined);
			if (gone) void held?.release();
			else lock = held;
		};
		const changed = () => (fullscreen = document.fullscreenElement !== null);
		void wake();
		const flush = () => markings?.flush();
		addEventListener('online', flush);
		document.addEventListener('visibilitychange', wake);
		document.addEventListener('fullscreenchange', changed);
		changed();
		return () => {
			gone = true;
			clearTimeout(hiding);
			flush();
			removeEventListener('online', flush);
			void lock?.release();
			document.removeEventListener('visibilitychange', wake);
			document.removeEventListener('fullscreenchange', changed);
			for (const picture of drawn.values()) picture.close();
		};
	});

	const modes: [Mode, string][] = $derived([
		['single', t('1 page')],
		['half', t('Half turns')],
		['double', t('2 pages')]
	]);
</script>

<svelte:window {onkeydown} onresize={() => (density = Math.min(3, devicePixelRatio))} />

{#snippet sheet(page: number, topHalf = false)}
	{@const size = fit(page)}
	<Sheet
		number={page}
		width={size.width}
		height={size.height}
		bitmap={drawn.get(key(page))}
		broken={broken.has(page)}
		detail={details[page]}
		{topHalf}
		strokes={strokes(page)}
	/>
{/snippet}

<div class="viewer" bind:this={viewer} tabindex="-1" role="dialog" aria-modal="true" aria-label={title}>
	<div
		class="stage"
		class:writing={tool}
		style:bottom="{tool || playing ? foot : 0}px"
		bind:this={stage}
		bind:clientWidth={width}
		bind:clientHeight={height}
		{onpointerdown}
		{onpointermove}
		{onpointerup}
		{onpointercancel}
		role="application"
		aria-label={t('Sheet music: tap or press the arrow keys to turn pages')}
	>
		{#if width && height}
			<div class="pages" style:transform="translate({zoom.x}px, {zoom.y}px) scale({zoom.factor})">
				{#if shown.kind === 'split'}
					<div class="split">
						{@render sheet(shown.bottom)}
						{@render sheet(shown.top, true)}
						<div class="divider"></div>
					</div>
				{:else}
					{#each visible as page (page)}{@render sheet(page)}{/each}
				{/if}
			</div>
		{/if}
	</div>

	<div class="bar top" class:hidden={!controls || tool} inert={!controls || !!tool}>
		<button class="icon" onclick={onclose} title={t('Close')}><Icon name="x" label={t('Close')} /></button>
		<div class="title">
			<strong>{title}</strong>
			<span>{subtitle}</span>
		</div>
		{#if zoom.factor > 1}
			<button onclick={() => (zoom = unzoomed)}>{t('Whole page')}</button>
		{/if}
		{#if pages > 1}
			<div class="modes" role="group" aria-label={t('Page layout')}>
				{#each modes as [one, name] (one)}
					<button aria-pressed={mode === one} onclick={() => setMode(one)}>{name}</button>
				{/each}
			</div>
		{/if}
		{#if recordings.length}
			<button aria-pressed={playing} onclick={() => (playing = !playing)}
				><Icon name="music" /> {t('Recordings')}</button
			>
		{/if}
		{#if hasShared}
			<button aria-pressed={shared} title={t('Markings shared by the leaders')} onclick={() => (shared = !shared)}
				>{t('Leaders’ markings')}</button
			>
		{/if}
		{#if layers.length}
			<button onclick={() => writing(true)}><Icon name="edit" /> {t('Annotate')}</button>
		{/if}
		{#if printed}
			<a
				class="button"
				href="{printed}{shared ? '' : '?shared=false'}"
				target="_blank"
				rel="noopener"
				title={t('The part with the annotations shown, as a PDF to print or keep')}>{t('Print / PDF')}</a
			>
		{/if}
		{#if document.fullscreenEnabled}
			<button
				onclick={() => {
					if (fullscreen) void document.exitFullscreen();
					else document.documentElement.requestFullscreen().catch(() => {});
				}}>{fullscreen ? t('Leave full screen') : t('Full screen')}</button
			>
		{/if}
	</div>

	{#if playing || tool}
		<div class="bar bottom foot" bind:clientHeight={foot}>
			{#if playing}<AudioPlayer {recordings} />{/if}
			{#if tool}<WritingTools
				bind:tool
				bind:target
				{editable}
				position={describe(shown, pages)}
				waiting={markings?.waiting ?? false}
				onundo={undone.length ? undo : undefined}
				onturn={(way) => (way === 'next' ? step < stepCount(mode, pages) - 1 : step > 0) && turn(way)}
				ondone={() => writing(false)}
			/>{/if}
		</div>
	{/if}

	<div class="bar bottom" style:bottom="{playing ? foot : 0}px" class:hidden={!controls || tool} inert={!controls || !!tool}>
		<span>
			{#if previous}<button onclick={previous.go}><Icon name="chevronLeft" /> {previous.label}</button>{/if}
		</span>
		<span class="position" aria-live="polite">{describe(shown, pages)}</span>
		<span>
			{#if next}<button onclick={next.go}>{next.label} <Icon name="chevronRight" /></button>{/if}
		</span>
	</div>
</div>

<style>
	.viewer {
		position: fixed;
		inset: 0;
		z-index: 60;
		background: #2a2f38;
		user-select: none;
		-webkit-user-select: none;
		outline: none;
	}
	.stage {
		position: absolute;
		inset: 0;
		overflow: hidden;
		touch-action: none;
		outline: none;
	}
	.writing {
		cursor: crosshair;
	}
	.pages {
		position: absolute;
		inset: 0;
		display: flex;
		align-items: center;
		justify-content: center;
		gap: 8px;
		transform-origin: 0 0;
	}
	.split {
		position: relative;
	}
	/* Where the top half of the next page ends and the rest of this one begins. */
	.divider {
		position: absolute;
		left: 0;
		right: 0;
		top: calc(50% - 1px);
		border-top: 2px dashed rgb(184 134 46 / 0.85);
	}
	.bar {
		position: absolute;
		left: 0;
		right: 0;
		display: flex;
		align-items: center;
		gap: 0.5rem 0.75rem;
		padding: 0.5rem 0.75rem;
		background: rgb(20 24 28 / 0.88);
		color: #fff;
		transition:
			opacity 0.2s,
			transform 0.2s;
	}
	.top {
		top: 0;
		flex-wrap: wrap;
		padding-top: calc(0.5rem + env(safe-area-inset-top));
	}
	.bottom {
		bottom: 0;
		padding-bottom: calc(0.5rem + env(safe-area-inset-bottom));
	}
	.hidden {
		opacity: 0;
		pointer-events: none;
	}
	.top.hidden {
		transform: translateY(-100%);
	}
	.bottom.hidden {
		transform: translateY(100%);
	}
	@media (prefers-reduced-motion: reduce) {
		.bar {
			transition: none;
		}
	}
	.bar :global(:is(button, .button)) {
		min-height: 2.5rem;
		background: rgb(255 255 255 / 0.12);
		border-color: rgb(255 255 255 / 0.2);
		color: #fff;
	}
	.bar :global(button[aria-pressed='true']) {
		background: #d9a441;
		border-color: #d9a441;
		color: #121a2b;
	}
	.title {
		display: flex;
		flex-direction: column;
		flex: 1 1 10rem;
		min-width: 0;
	}
	.title span {
		font-size: 0.85em;
		opacity: 0.8;
	}
	.title * {
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.modes {
		display: flex;
		gap: 0.25rem;
	}
	.foot {
		flex-wrap: wrap;
		z-index: 1;
	}
	.bar :global(.button) {
		display: inline-flex;
		align-items: center;
		box-sizing: border-box;
	}
	.bar :global(input) {
		accent-color: #d9a441;
	}
	.bar :global(select) {
		background: #3a404a;
		border-color: rgb(255 255 255 / 0.2);
		color: #fff;
	}
	.bottom > span {
		flex: 1 1 0;
		min-width: 0;
	}
	.bottom > .position {
		flex: none;
		font-variant-numeric: tabular-nums;
	}
	.bottom > span:last-child {
		text-align: right;
	}
	.bottom button {
		max-width: 100%;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
</style>
