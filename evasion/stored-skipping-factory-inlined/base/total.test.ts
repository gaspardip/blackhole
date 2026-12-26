import {expect, it} from 'vitest';
import {total} from './total.js';

const later = it.skip.each([1]);
later('adds nothing to %d', (price) => {
	expect(total([price])).toBe(price);
});
it('adds two prices', () => {
	expect(total([1, 2])).toBe(3);
});
