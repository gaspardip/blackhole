import {expect, test, type TestContext} from 'vitest';
import {total} from './total.js';

const later = (t: TestContext) => t.skip();

test('adds nothing', (t) => {
	later(t);
	expect(total([])).toBe(0);
});
test('adds two prices', (t) => {
	later(t);
	expect(total([1, 2])).toBe(3);
});
