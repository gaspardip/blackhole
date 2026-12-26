import {fakeAsync, tick} from '@angular/core/testing';
import {describe, expect, it} from 'vitest';
import {total} from './total.js';

describe.skip('refunds', () => {
	it('rejects a refund', () => {
		expect(total([-1])).toBe(0);
	});
	it('adds two prices', fakeAsync(() => {
		tick();
		expect(total([1, 2])).toBe(3);
	}));
});
describe('a cart', () => {
	it('adds nothing', () => {
		expect(total([])).toBe(0);
	});
});
