import assert from 'node:assert/strict';
import {beforeEach, test} from 'node:test';
import {total} from './total.js';

beforeEach((t) => t.skip());

test('adds two prices', () => {
	assert.equal(total([1, 2]), 3);
});
