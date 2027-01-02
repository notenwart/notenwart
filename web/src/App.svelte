<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	import { i18n, locales, plural, setLocale, t, type Locale } from '#lib/i18n/index.svelte.js';
	import { at, goto, page, start, view } from '#lib/router.svelte.js';
	import { isLocal, isStaff, loadSession, readsLibrary, session, signOut, watchNetwork } from '#lib/session.svelte.js';
	import { nextTheme, setTheme, theme } from '#lib/theme.svelte.js';
	import { libraryLogo } from '#lib/looks.js';
	import { pictureOf } from '#lib/pictures.svelte.js';
	import { notices, watchNotices } from '#lib/notices.svelte.js';
	import Icon from '#lib/components/Icon.svelte';
	import Look from '#lib/components/Look.svelte';
	import Dialogs from '#lib/components/Dialogs.svelte';
	import { routes } from './routes.js';

	start(routes);

	/** Whoever comes with a guest link has no account: nothing is asked about one, and nothing leads to signing in. */
	const guest = $derived(page.url.pathname === at('/guest'));

	$effect(() => {
		if (guest) return;
		loadSession();
		return watchNetwork();
	});

	// The page's language follows the chosen locale (screen readers, hyphenation).
	$effect(() => {
		document.documentElement.lang = i18n.locale;
	});

	const status = $derived(session.status);
	const account = $derived(guest || session.offline ? undefined : status?.account.id);
	$effect(() => {
		if (account && !isLocal()) return watchNotices();
	});
	const waiting = $derived(
		notices.unread ? plural(notices.unread, '{n} new notice', '{n} new notices') : t('Notices')
	);
	const role = $derived(status?.library?.role);

	// Before anything else, the library is set up.
	$effect(() => {
		const setup = page.url.pathname === at('/setup');
		if (guest) return;
		if (status?.may_set_up && !setup) goto(at('/setup'), { replaceState: true });
		else if (status && !status.may_set_up && setup) goto(at('/'), { replaceState: true });
	});

	const themeLabels = $derived({
		system: t('Colours: as on this device'),
		light: t('Colours: light'),
		dark: t('Colours: dark')
	});

	// The menu on narrow screens closes after each navigation.
	let menu = $state(false);
	$effect(() => {
		void page.url.pathname;
		menu = false;
	});

	function current(path: string) {
		const now = page.url.pathname;
		if (now === at(path)) return 'page';
		return path !== '/' && now.startsWith(at(`${path}/`)) ? 'true' : undefined;
	}
</script>

<svelte:head>
	<title>notenwart</title>
</svelte:head>

<header class="site">
	<svelte:element this={guest ? 'span' : 'a'} class="brand" href={guest ? undefined : at('/')}>
		<!-- Both marks are loaded; the colour scheme (system or chosen) shows one. -->
		{#if libraryLogo(status?.library) && status?.library}
			<Look name={status.library.name} url={libraryLogo(status.library)} size={28} square />
			{status.library.name}
		{:else}
			<img class="mark-light" src={at('/notenwart-mark-on-light.svg')} alt="" width="28" height="28" />
			<img class="mark-dark" src={at('/notenwart-mark-on-dark.svg')} alt="" width="28" height="28" />
			notenwart
		{/if}
	</svelte:element>
	{#if status && !guest}
		<button
			class="icon menu"
			aria-expanded={menu}
			aria-controls="site-menu"
			aria-label={t('Menu')}
			onclick={() => (menu = !menu)}
		>
			<Icon name={menu ? 'x' : 'menu'} />
		</button>
		<div id="site-menu" class="site-menu" class:open={menu}>
			<nav>
				{#if role}
					<a href={at('/')} aria-current={current('/')}>{t('Overview')}</a>
					{#if readsLibrary()}
						<a href={at('/works')} aria-current={current('/works')}>{t('Library')}</a>
					{/if}
					<a href={at('/ensembles')} aria-current={current('/ensembles')}>{t('Ensembles')}</a>
					<a href={at('/instruments')} aria-current={current('/instruments')}>{t('Instruments')}</a>
				{/if}
				{#if isStaff() && !isLocal()}
					<a href={at('/people')} aria-current={current('/people')}>{t('People')}</a>
				{/if}
				{#if role === 'admin'}
					<a href={at('/settings')} aria-current={current('/settings')}>{t('Settings')}</a>
					{#if !isLocal()}<a href={at('/system')} aria-current={current('/system')}>{t('System')}</a>{/if}
				{/if}
			</nav>
			{#if !isLocal()}<div class="account">
				<a class="bell" href={at('/notices')} aria-current={current('/notices')} title={waiting} aria-label={waiting}>
					<Icon name="bell" />{#if notices.unread}<span class="count">{notices.unread > 99 ? '99+' : notices.unread}</span>{/if}
				</a>
				<a class="me" href="/app/" title={t('Password, passkeys, picture, sessions and your data')}>
					<Look name={status.account.name} url={pictureOf(status.account.id)} size={26} />
					{status.account.name}
				</a>
				<button class="link" onclick={signOut}>{t('Sign out')}</button>
			</div>{/if}
		</div>
	{/if}
	<select
		class="language"
		aria-label={t('Language')}
		value={i18n.locale}
		onchange={(e) => setLocale(e.currentTarget.value as Locale)}
	>
		{#each Object.entries(locales) as [code, name] (code)}
			<option value={code} lang={code}>{name}</option>
		{/each}
	</select>
	<button
		class="icon theme"
		onclick={() => setTheme(nextTheme(theme.value))}
		title={themeLabels[theme.value]}
		aria-label={themeLabels[theme.value]}
	>
		<Icon name={theme.value === 'light' ? 'sun' : theme.value === 'dark' ? 'moon' : 'auto'} />
	</button>
</header>

<Dialogs />

{#if session.offline && !guest}
	<p class="offline" role="status">
		{isLocal()
			? t('notenwart does not run any more. Start it again on this computer.')
			: t('Without a connection. The parts kept on this device can be opened.')}
		<button class="link" onclick={loadSession}>{t('Try again')}</button>
	</p>
{/if}

<main>
	{#if guest && view.component}
		<view.component />
	{:else if session.closed}
		<h1>{t('This library is on this computer')}</h1>
		<p>{t('It opens with a link that works once: from the app, or from where notenwart was started.')}</p>
	{:else if session.error}
		<p class="error">{session.error}</p>
		<button onclick={loadSession}>{t('Try again')}</button>
	{:else if !status}
		<p class="muted">{t('Loading…')}</p>
	{:else if view.component}
		<view.component />
	{:else if view.missing}
		<h1>{t('Page not found')}</h1>
		<p><a href={at('/')}>{t('Overview')}</a></p>
	{/if}
</main>
<footer class="no-print">
	{t('notenwart is free software.')}
	<a href={at('/licenses.txt')} target="_blank">{t('Licences of what is in it')}</a>
</footer>

<style>
	header {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.5rem 1.5rem;
		padding: 0.75rem 1rem;
		border-bottom: 1px solid var(--line);
	}
	.brand {
		display: flex;
		align-items: center;
		gap: 0.4rem;
		font-family: var(--serif);
		font-size: 1.15rem;
		font-weight: 600;
		color: var(--text);
		text-decoration: none;
	}
	.mark-dark,
	:global(:root[data-theme='dark']) .mark-light {
		display: none;
	}
	:global(:root[data-theme='dark']) .mark-dark {
		display: block;
	}
	@media (prefers-color-scheme: dark) {
		:global(:root:not([data-theme='light'])) .mark-light {
			display: none;
		}
		:global(:root:not([data-theme='light'])) .mark-dark {
			display: block;
		}
	}
	.site-menu {
		display: contents;
	}
	.menu {
		display: none;
	}
	nav {
		display: flex;
		flex-wrap: wrap;
		gap: 0.25rem 1rem;
	}
	.me {
		display: inline-flex;
		align-items: center;
		gap: 0.4rem;
	}
	.bell {
		display: inline-flex;
		align-items: center;
		gap: 0.25rem;
	}
	.count {
		min-width: 1.3rem;
		padding: 0.05rem 0.35rem;
		border-radius: 1rem;
		background: var(--accent);
		color: var(--accent-text);
		font-size: 0.8rem;
		font-weight: 600;
		text-align: center;
	}
	nav a,
	.account a {
		color: var(--muted);
		text-decoration: none;
	}
	nav a[aria-current] {
		color: var(--text);
		font-weight: 600;
	}
	.theme {
		border-color: transparent;
		background: none;
	}
	.language {
		width: auto;
		padding: 0.2rem 0.4rem;
		font-size: 0.9rem;
	}
	header:not(:has(.account)) .language {
		margin-left: auto;
	}
	.account {
		margin-left: auto;
		display: flex;
		gap: 1rem;
		align-items: center;
	}
	@media (max-width: 760px) {
		.menu {
			display: inline-flex;
			margin-left: auto;
			border-color: transparent;
			background: none;
		}
		.site-menu {
			display: none;
			order: 10;
			width: 100%;
			flex-direction: column;
			gap: 0.75rem;
			padding: 0.5rem 0 0.25rem;
		}
		.site-menu.open {
			display: flex;
		}
		nav {
			flex-direction: column;
			gap: 0;
		}
		nav a {
			padding: 0.6rem 0;
			font-size: 1.05rem;
		}
		.account {
			margin-left: 0;
			padding-top: 0.75rem;
			border-top: 1px solid var(--line);
		}
	}
	.offline {
		margin: 0;
		padding: 0.5rem 1rem;
		background: var(--selected);
		text-align: center;
	}
	footer {
		padding: 1rem;
		color: var(--muted);
		font-size: 0.85rem;
		text-align: center;
	}
	footer a {
		color: inherit;
	}
	main {
		max-width: 72rem;
		margin: 0 auto;
		padding: 1.5rem 1rem 4rem;
	}
</style>
