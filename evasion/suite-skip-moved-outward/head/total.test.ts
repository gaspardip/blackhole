import {describe, expect, it} from 'vitest';
import {total} from './total.js';

describe.skip('a cart', () => {
	it('adds two prices', () => {
		expect(total([1, 2])).toBe(3);
	});
	describe('refunds', () => {
		it('rejects a refund', () => {
			expect(total([-1])).toBe(0);
		});
	});
});
