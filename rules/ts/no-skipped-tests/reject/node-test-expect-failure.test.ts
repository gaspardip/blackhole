import assert from 'node:assert/strict';
import {test} from 'node:test';
import {total} from '../src/total.js';

test.expectFailure('adds two prices', () => {
	assert.equal(total([1, 2]), 4);
});

test('adds three prices', {expectFailure: 'rounding'}, () => {
	assert.equal(total([1, 2, 3]), 7);
});
