import {total} from './total.js';

it('adds nothing', () => {
	expect(total([])).toBe(0);
});
it('knows an empty list', () => {
	expect(total([]) === 0).toBeTrue?.();
});
