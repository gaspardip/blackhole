import {expect, test} from 'vitest';
import {total} from './total.js';

const off = context => {
	context.skip();
};
test('skip that is never reached', context => {
	expect(total([1])).toBe(1);
	return;
	off(context);
});
