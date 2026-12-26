import assert from 'node:assert/strict';
import test from 'node:test';
import {total} from './total.js';

test('adds two prices', () => {
	assert.equal(total([1, 2]), 3);
	assert.equal(total([2, 1]), 3);
});

test('adds no prices');
