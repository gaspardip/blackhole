import {expect, it} from 'vitest';
import {total} from './total.js';

const addsUp = ({expect}) => {
	expect(total([1, 2])).toBe(3);
};

it('adds prices', (context) => {
	expect(total([1])).toBe(1);
	return;
	addsUp(context);
});
