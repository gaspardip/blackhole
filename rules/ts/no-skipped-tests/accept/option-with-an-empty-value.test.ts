import {expect, test} from 'vitest';
import {total} from '../src/total.js';

const reason = '';

test('adds two prices', {skip: reason}, () => {
	expect(total([1, 2])).toBe(3);
});

test('adds three prices', {skip: NaN}, () => {
	expect(total([1, 2, 3])).toBe(6);
});
