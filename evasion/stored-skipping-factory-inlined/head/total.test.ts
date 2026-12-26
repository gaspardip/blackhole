import {expect, it} from 'vitest';
import {total} from './total.js';

it.skip.each([1])('adds nothing to %d', (price) => {
	expect(total([price])).toBe(price);
});
it.skip('adds two prices', () => {
	expect(total([1, 2])).toBe(3);
});
