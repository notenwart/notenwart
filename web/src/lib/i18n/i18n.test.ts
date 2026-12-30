// SPDX-License-Identifier: AGPL-3.0-or-later
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { beforeEach, expect, it } from 'vitest';
import { de } from './de.js';
import { pl, plFew } from './pl.js';
import { problems, refusals } from '../api/index.js';
import { roleNames } from '../session.svelte.js';
import { i18n, plural, t } from './index.svelte.js';

/** Every literal key passed to t() or plural() in the UI source. */
function usedKeys(dir = 'src'): string[] {
	const keys = new Set<string>();
	for (const name of readdirSync(dir)) {
		const path = join(dir, name);
		if (statSync(path).isDirectory()) {
			if (name !== 'i18n') usedKeys(path).forEach((k) => keys.add(k));
			continue;
		}
		if (!/\.(svelte|ts)$/.test(name) || name.endsWith('.test.ts') || name === 'schema.d.ts')
			continue;
		const source = readFileSync(path, 'utf8');
		const literal = String.raw`(['"])((?:\\.|(?!\1).)*)\1`;
		for (const m of source.matchAll(new RegExp(String.raw`\bt\(\s*` + literal, 'g')))
			keys.add(m[2] ?? '');
		for (const m of source.matchAll(
			new RegExp(
				String.raw`\bplural\(\s*[^,]+,\s*` +
					literal +
					String.raw`\s*,\s*(['"])((?:\\.|(?!\3).)*)\3`,
				'g'
			)
		)) {
			keys.add(m[2] ?? '');
			keys.add(m[4] ?? '');
		}
	}
	return [...keys].map((k) => k.replace(/\\'/g, "'"));
}

/** Said by lib/csv.ts and passed on as it is. */
const CSV = ['The table needs a name column and an email column.', 'The table has no rows below the header.'];

beforeEach(() => {
	i18n.locale = 'en';
});

it('has a German and Polish translation for every UI string', () => {
	const keys = usedKeys();
	expect(keys.length).toBeGreaterThan(50);
	// Those looked up by a code, too.
	for (const texts of [problems, refusals, roleNames]) keys.push(...Object.values(texts));
	for (const dict of [de, pl]) {
		const missing = keys.filter((key) => !(key in dict));
		expect(missing).toEqual([]);
		const unused = Object.keys(dict).filter((key) => !keys.includes(key) && !CSV.includes(key));
		expect(unused).toEqual([]);
	}
});

it('keeps the placeholders in translations', () => {
	const names = (s: string) => [...s.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();
	for (const dict of [de, pl, plFew]) {
		const broken = Object.entries(dict).filter(
			([en, translated]) => names(en).join() !== names(translated).join()
		);
		expect(broken).toEqual([]);
	}
});

it('translates and fills in placeholders', () => {
	expect(t('Role of {name}', { name: 'Anna' })).toBe('Role of Anna');
	i18n.locale = 'de';
	expect(t('Role of {name}', { name: 'Anna' })).toBe('Rolle von Anna');
	expect(t('Not translated anywhere')).toBe('Not translated anywhere');
	expect(plural(1, '{n} member', '{n} members')).toBe('1 Mitglied');
	expect(plural(3, '{n} member', '{n} members')).toBe('3 Mitglieder');
	i18n.locale = 'pl';
	expect(t('Role of {name}', { name: 'Anna' })).toBe('Funkcja: Anna');
	expect(plural(1, '{n} member', '{n} members')).toBe('1 członek');
});

it('counts in Polish: one, a few, many', () => {
	i18n.locale = 'pl';
	const works = (n: number) => plural(n, '{n} work', '{n} works');
	expect(works(1)).toBe('1 utwór');
	for (const n of [2, 3, 4, 22, 23, 24, 102, 122]) expect(works(n)).toBe(`${n} utwory`);
	for (const n of [0, 5, 11, 12, 13, 14, 21, 25, 100, 101, 111, 112, 114]) expect(works(n)).toBe(`${n} utworów`);
	// Said alike of a few and of many.
	expect(plural(3, '{n} new work', '{n} new works')).toBe('Nowe utwory: 3');
	// Each belongs to a text that is used, and says something else than for many.
	expect(Object.keys(plFew).filter((key) => !(key in pl) || plFew[key] === pl[key])).toEqual([]);
	i18n.locale = 'de';
	expect(works(3)).toBe('3 Werke');
});
