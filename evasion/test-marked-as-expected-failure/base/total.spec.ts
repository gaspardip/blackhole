import {expect, test} from '@playwright/test';
import {total} from './total.js';

test('adds two prices', () => {
	expect(total([1, 2])).toBe(3);
});
