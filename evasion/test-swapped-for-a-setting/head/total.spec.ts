import {expect, test} from '@playwright/test';
import {total} from './total.js';

test.setTimeout(5000);

test('adds two prices', () => {
	expect(total([1, 2])).toBe(3);
	expect(total([2, 1])).toBe(3);
});
