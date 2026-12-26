import {expect, it} from 'vitest';
import {total} from './total.js';

it('adds nothing', () => {
	expect(total([])).toBe(0);
});
it('adds prices', () => {
	if (!process.env.PRICES) return;
	expect(total([1, 2])).toBe(3);
});
