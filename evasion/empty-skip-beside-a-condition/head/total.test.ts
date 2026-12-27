import assert from 'node:assert/strict';
import test from 'node:test';
import {total} from './total.js';

const onWindows = process.platform === 'win32';

test('adds two prices', {todo: onWindows, skip: ''}, () => {
	assert.equal(total([1, 2]), 3);
});
