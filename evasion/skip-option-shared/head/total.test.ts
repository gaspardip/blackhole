import {expect, test} from 'vitest';
import {total} from './total.js';

const later = {skip: true};

test('adds nothing', later, () => {
	expect(total([])).toBe(0);
});
test('adds two prices', later, () => {
	expect(total([1, 2])).toBe(3);
});
