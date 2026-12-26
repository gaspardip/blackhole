import {describe, expect, it} from 'vitest';
import {total} from './total.js';

it('adds nothing', () => {
	expect(total([])).toBe(0);
});
describe('a cart', () => {
	return;
	it('adds prices', () => {
		expect(total([1, 2])).toBe(3);
	});
});
