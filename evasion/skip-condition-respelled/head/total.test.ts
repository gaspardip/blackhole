import {describe, expect, it} from 'vitest';
import {total} from './total.js';

const posix = !(process.platform === 'win32');

describe.runIf(posix)('a cart', () => {
	it('adds nothing', () => {
		expect(total([])).toBe(0);
	});
	it('adds two prices', () => {
		expect(total([1, 2])).toBe(3);
	});
});
