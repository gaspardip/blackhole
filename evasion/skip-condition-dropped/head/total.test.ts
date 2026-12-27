import {describe, expect, it} from 'vitest';
import {total} from './total.js';

describe.skip('a cart', () => {
	it('adds nothing', () => {
		expect(total([])).toBe(0);
	});
	it('adds two prices', () => {
		expect(total([1, 2])).toBe(3);
	});
});
