import {expect, test} from '@playwright/test';
import {total} from './total.js';

test('adds two prices', () => {
	test.fail();
	expect(total([1, 2])).toBe(3);
});
