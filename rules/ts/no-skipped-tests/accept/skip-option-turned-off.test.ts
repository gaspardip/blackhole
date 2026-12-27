import assert from 'node:assert/strict';
import {test} from 'node:test';
import {total} from './total.js';

const off = false;

test('constant', {skip: off}, () => {
	assert.equal(total([1]), 1);
});
test('undefined', {skip: undefined}, () => {
	assert.equal(total([1]), 1);
});
test('focused by nothing', {only: ''}, () => {
	assert.equal(total([1]), 1);
});
