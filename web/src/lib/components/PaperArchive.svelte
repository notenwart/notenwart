<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The paper of a work, for the staff: where it is kept, and who has something of it. -->
<script lang="ts">
	import { api, message, type Loan, type Person } from '#lib/api/index.js';
	import { formatDate } from '#lib/dates.js';
	import { notify } from '#lib/dialog.svelte.js';
	import { t } from '#lib/i18n/index.svelte.js';
	import { giveBack, lent, overdue } from '#lib/loans.js';
	import { isLocal } from '#lib/session.svelte.js';
	import LoanForm from './LoanForm.svelte';

	interface Props {
		work: string;
		place: string | null | undefined;
		/** The labels of its parts. */
		labels: string[];
	}
	let { work, place, labels }: Props = $props();

	let loans = $state.raw<Loan[]>([]);
	let borrowers = $state.raw<Person[]>([]);

	$effect(() => {
		void load(work);
		if (!isLocal()) api.GET('/notenwart/api/v1/people').then(({ data }) => (borrowers = data ?? []));
	});

	async function load(of = work) {
		const { data } = await api.GET('/notenwart/api/v1/works/{work}/loans', { params: { path: { work: of } } });
		if (of === work) loans = data ?? [];
	}

	async function returned(loan: Loan) {
		const { error } = await giveBack(loan);
		if (error) notify(message(error), 'error');
		await load();
	}
</script>

<p class="muted">
	{place ? t('Kept in: {place}', { place }) : t('No place in the archive yet (set it under “Edit details”).')}
</p>
{#if loans.length}
	<ul>
		{#each loans as loan (loan.id)}
			<li class:returned={!!loan.returned_on}>
				<span class="what">
					<strong>{lent(loan)}</strong> – {loan.borrower_name}
					<span class="muted">
						{t('since {date}', { date: formatDate(loan.lent_on) })}
						{#if loan.returned_on}· {t('returned {date}', { date: formatDate(loan.returned_on) })}{/if}
					</span>
					{#if !loan.returned_on && loan.due_on}
						<span class={overdue(loan) ? 'late' : 'muted'}>· {t('until {date}', { date: formatDate(loan.due_on) })}</span>
					{/if}
				</span>
				{#if !loan.returned_on}<button onclick={() => returned(loan)}>{t('Returned')}</button>{/if}
			</li>
		{/each}
	</ul>
{/if}
<LoanForm {work} items={[t('Complete set'), ...labels]} {borrowers} onlent={() => load()} />

<style>
	ul {
		list-style: none;
		margin: 0 0 1rem;
		padding: 0;
	}
	li {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.5rem;
		min-height: 2.75rem;
		border-bottom: 1px solid var(--line);
	}
	.what {
		flex: 1 1 14rem;
		overflow-wrap: anywhere;
	}
	.returned strong {
		font-weight: normal;
	}
	.late {
		color: var(--danger);
		font-weight: 600;
	}
</style>
