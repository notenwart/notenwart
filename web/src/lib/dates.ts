// SPDX-License-Identifier: AGPL-3.0-or-later
import { i18n } from './i18n/index.svelte.js';

/** "25 April 2027", "25. April 2027" or "25 kwietnia 2027" for a day as 2027-04-25, whatever the time zone. */
export function formatDate(day: string): string {
	const tag = i18n.locale === 'de' ? 'de-DE' : i18n.locale === 'pl' ? 'pl-PL' : 'en-GB';
	return new Intl.DateTimeFormat(tag, {
		dateStyle: 'long',
		timeZone: 'UTC'
	}).format(new Date(`${day}T00:00:00Z`));
}

/** The day so many days from today where the device is. */
export function inDays(days: number, now = new Date()): string {
	return today(new Date(now.getFullYear(), now.getMonth(), now.getDate() + days));
}

/** Today where the device is, as 2027-04-25. */
export function today(now = new Date()): string {
	const two = (n: number) => String(n).padStart(2, '0');
	return `${now.getFullYear()}-${two(now.getMonth() + 1)}-${two(now.getDate())}`;
}
