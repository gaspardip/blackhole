import assert from 'node:assert/strict';
import {test} from 'node:test';
import {other, own, slow} from './names.js';
import {total} from '../src/total.js';

test[own] = test[other];
const chosen = test[own] ??= slow;
chosen('adds two prices', () => {
	assert.equal(total([1, 2]), 3);
});
