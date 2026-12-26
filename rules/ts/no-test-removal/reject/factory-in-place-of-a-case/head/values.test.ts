import {expect, test} from 'vitest';

const rows = test.each;
rows([[1]]);
test('first', () => {
	expect(first()).toBe(true);
	expect(first(2)).toBe(false);
});
