import assert from 'node:assert/strict';
import {test} from 'node:test';
import {origin, own, slow} from './names.js';
import {total} from '../src/total.js';

test[own] = slow;
test('adds two prices', function () {
	this[origin] = new URL('http://localhost:9999');
	assert.equal(total([1, 2]), 3);
});
