import {describe, expect, it} from 'vitest';
import {total} from './total.js';

describe('a cart', () => {
	it('rejects a refund', () => {
		expect(total([-1])).toBe(0);
	});
	it.skip('adds two prices', () => {
		expect(total([1, 2])).toBe(3);
	});
});
