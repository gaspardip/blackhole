import {expect, it} from 'vitest';
import {register} from './register.js';
import {total} from './total.js';

register(it);
it('adds nothing', () => {
	expect(total([])).toBe(0);
});
it('adds two prices', () => {
	expect(total([1, 2])).toBe(3);
});
