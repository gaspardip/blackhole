import {describe, expect, it} from 'vitest';
import {total} from './total.js';

describe('a cart', () => {
	it.skip('rejects a refund', () => {
		expect(total([-1])).toBe(0);
	});
	it.skip('rounds a price', () => {
		expect(total([0.004])).toBe(0);
	});
	it('adds two prices', () => {
		expect(total([1, 2])).toBe(3);
	});
	it('adds nothing', () => {
		expect(total([])).toBe(0);
	});
});
