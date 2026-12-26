import assert from 'node:assert/strict';
import {test as nodeTest} from 'node:test';
import {expect, test} from 'vitest';
import {total} from '../src/total.js';

test('adds two prices', {fails: false, only: false}, () => {
	expect(total([1, 2])).toBe(3);
});

nodeTest('adds three prices', {expectFailure: false}, () => {
	assert.equal(total([1, 2, 3]), 6);
});
