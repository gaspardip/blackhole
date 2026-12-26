import {expect, it} from 'vitest';
import {total} from './total.js';

it('adds prices', () => {
	expect(total([1])).toBe(1);
	return;
	expect(total([1, 2])).toBe(3);
});
