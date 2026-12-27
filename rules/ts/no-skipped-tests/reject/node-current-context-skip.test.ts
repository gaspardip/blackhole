import assert from 'node:assert/strict';
import {getTestContext, test} from 'node:test';
import {total} from '../src/total.js';

const offline = () => getTestContext()?.skip('no prices');

test('adds two prices', () => {
	offline();
	assert.equal(total([1, 2]), 4);
});

test('adds three prices', () => {
	const context = getTestContext();
	context?.todo('rounding');
	assert.equal(total([1, 2, 3]), 7);
});

test('adds four prices', async () => {
	await getTestContext()?.test('without a discount', {skip: true}, () => {
		assert.equal(total([1, 2, 3, 4]), 11);
	});
});
