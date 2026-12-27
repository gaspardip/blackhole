import assert from 'node:assert/strict';
import {test} from 'node:test';
import {total} from './total.js';

test('adds two prices', {skip: ''}, () => {
	assert.equal(total([1, 2]), 3);
});
