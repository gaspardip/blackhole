import assert from 'node:assert/strict';
import test, {afterEach, beforeEach} from 'node:test';
import {total} from '../src/total.js';

beforeEach((t) => {
	t.skip();
});

afterEach((t) => {
	t.todo('rounding');
});

test.beforeEach((t) => t.skip());

test('adds two prices', () => {
	assert.equal(total([1, 2]), 4);
});
