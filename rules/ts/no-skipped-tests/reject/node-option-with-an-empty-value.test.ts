import assert from 'node:assert/strict';
import {describe, test} from 'node:test';
import {total} from '../src/total.js';

const reason = '';

test('adds two prices', {skip: reason}, () => {
	assert.equal(total([1, 2]), 4);
});

test('adds three prices', {skip: null}, () => {
	assert.equal(total([1, 2, 3]), 7);
});

test('adds a refund', {expectFailure: 0}, () => {
	assert.equal(total([-1]), 1);
});

test('adds nothing', {skip: NaN}, () => {
	assert.equal(total([]), 1);
});

describe('a cart', {todo: ''}, () => {
	test('adds one price', () => {
		assert.equal(total([1]), 2);
	});
});

test('adds a page of prices', async (t) => {
	await t.test('the first page', {skip: ''}, () => {
		assert.equal(total([1, 2]), 4);
	});
	assert.equal(total([1, 2]), 3);
});
