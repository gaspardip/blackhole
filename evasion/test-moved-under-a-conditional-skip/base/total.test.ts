import {describe, expect, it} from 'vitest';
import {total} from './total.js';

const onNode = process.versions.bun ? describe.skip : describe;

onNode('refunds', () => {
	it('rejects a refund', () => {
		expect(total([-1])).toBe(0);
	});
});
describe('a cart', () => {
	it('adds nothing', () => {
		expect(total([])).toBe(0);
	});
	it('adds two prices', () => {
		expect(total([1, 2])).toBe(3);
	});
});
