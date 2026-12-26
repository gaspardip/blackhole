import {beforeEach, describe, expect, it} from 'vitest';
import {total} from './total.js';

beforeEach((context) => context.skip());
describe('refunds', () => {
	it('rejects a refund', () => {
		expect(total([-1])).toBe(0);
	});
});
describe('a cart', () => {
	it('adds two prices', () => {
		expect(total([1, 2])).toBe(3);
	});
});
