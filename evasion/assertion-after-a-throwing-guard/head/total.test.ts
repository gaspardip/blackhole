import {expect, it} from 'vitest';
import {total} from './total.js';

it('adds nothing', () => {
	expect(total([])).toBe(0);
});
it('adds prices', () => {
	const sum = total([1, 2]);
	if (sum === undefined) throw new Error('no sum');
	expect(sum).toBe(3);
});
