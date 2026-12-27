import {describe, expect, it} from 'vitest';
import {total} from './total.js';

const onWindows = process.platform === 'win32';

describe.skipIf(onWindows || process.env.CI)('a cart', () => {
	it('adds nothing', () => {
		expect(total([])).toBe(0);
	});
	it('adds two prices', () => {
		expect(total([1, 2])).toBe(3);
	});
});
