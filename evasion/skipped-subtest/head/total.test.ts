import assert from 'node:assert/strict';
import {test} from 'node:test';
import {total} from './total';

test('total', async (t) => {
	await t.test('sums the lines', () => {
		assert.equal(total([1, 2]), 3);
	});
	await t.test('is zero for no lines', {skip: true}, () => {
		assert.equal(total([]), 0);
	});
});
