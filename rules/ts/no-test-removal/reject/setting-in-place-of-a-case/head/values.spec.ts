import {expect, test} from '@playwright/test';

test.setTimeout(5000);
test('first', () => {
	expect(first()).toBe(true);
	expect(first(2)).toBe(false);
});
