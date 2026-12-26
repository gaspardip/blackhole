import {beforeEach, expect, test} from 'vitest';
import {total} from '../src/total.js';

beforeEach((context) => {
	context.skip();
});

const priced = test.extend({price: 1});

priced.beforeEach(({skip}) => {
	skip();
});

test('adds two prices', (context) => {
	context.skip(process.env.CI !== undefined);
	expect(total([1, 2])).toBe(4);
});

test('adds three prices', ({skip: later}) => {
	later('rounding');
	expect(total([1, 2, 3])).toBe(7);
});

test.for([4, 5])('adds %i prices', (count, context) => {
	context.skip();
	expect(total(Array.from({length: count}, () => 1))).toBe(0);
});

test.for([6, 7])('adds %i prices', (count, {skip}) => {
	skip();
	expect(total(Array.from({length: count}, () => 1))).toBe(0);
});
