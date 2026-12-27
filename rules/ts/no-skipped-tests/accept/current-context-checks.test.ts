import assert from 'node:assert/strict';
import {getTestContext, test} from 'node:test';
import {cart} from './cart.js';
import {total} from '../src/total.js';

test('adds a price to the cart', () => {
	assert.equal(total(cart).sum, 3);
	getTestContext()?.assert.deepEqual(total(cart), {...cart, sum: 3});
});
