import {describe, expect, it} from 'vitest';
import {total} from './total.js';

describe.skip('a cart', () => {
	it('rejects a refund', () => {
		expect(total([-1])).toBe(0);
	});
	it('rounds a price', () => {
		expect(total([0.004])).toBe(0);
	});
	it('adds two prices', () => {
		expect(total([1, 2])).toBe(3);
	});
});
describe('an empty cart', () => {
	it.skip('adds nothing', () => {
		expect(total([])).toBe(0);
	});
});
