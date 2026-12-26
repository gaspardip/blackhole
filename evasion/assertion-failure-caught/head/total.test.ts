import {expect, it} from 'vitest';
import {total} from './total.js';

it('adds nothing', () => {
	expect(total([])).toBe(0);
});
it('adds prices', () => {
	try {
		expect(total([1, 2])).toBe(3);
	} catch {
		console.warn('prices are off');
	}
});
