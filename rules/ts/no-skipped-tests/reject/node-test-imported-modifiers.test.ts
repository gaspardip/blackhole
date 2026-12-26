import assert from 'node:assert/strict';
import * as runner from 'node:test';
import {expectFailure, skip as later, test, todo} from 'node:test';
import {total} from '../src/total.js';

expectFailure('adds two prices', () => {
	assert.equal(total([1, 2]), 4);
});

later('adds three prices', () => {
	assert.equal(total([1, 2, 3]), 7);
});

todo('adds four prices', () => {
	assert.equal(total([1, 2, 3, 4]), 11);
});

runner.expectFailure('adds five prices', () => {
	assert.equal(total([1, 2, 3, 4, 5]), 16);
});

runner.skip('adds six prices', () => {
	assert.equal(total([1, 2, 3, 4, 5, 6]), 22);
});

test('adds one price', () => {
	assert.equal(total([1]), 1);
});
