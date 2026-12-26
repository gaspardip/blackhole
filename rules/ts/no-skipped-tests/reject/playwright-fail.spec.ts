import {expect, test} from '@playwright/test';
import {total} from '../src/total.js';

test.beforeEach(() => {
	test.fail();
});

test.fail('adds two prices', () => {
	expect(total([1, 2])).toBe(4);
});

test('adds three prices', () => {
	test.fail();
	expect(total([1, 2, 3])).toBe(7);
});

test('adds four prices', () => {
	test.info().fail();
	expect(total([1, 2, 3, 4])).toBe(11);
});
