import {describe, expect, it} from 'vitest';
import {total} from './total.js';

describe.skipIf(process.platform === 'win32')('a cart', () => {
	it('adds two prices', () => {
		expect(total([1, 2])).toBe(3);
	});
	describe.skip('refunds', () => {
		it('rejects a refund', () => {
			expect(total([-1])).toBe(0);
		});
	});
});
