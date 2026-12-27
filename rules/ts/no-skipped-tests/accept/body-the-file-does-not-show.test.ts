import {fakeAsync, tick} from '@angular/core/testing';
import {describe, expect, it} from 'vitest';
import {cases, refunds, rejects, titles} from './cases.js';
import {total} from '../src/total.js';

it('adds two prices', fakeAsync(() => {
	tick();
	expect(total([1, 2], {timeout: 500})).toBe(3);
}));
describe('refunds', refunds);
it(titles.rejects, rejects);
for (const row of cases) {
	it(row.title, row.run);
}
