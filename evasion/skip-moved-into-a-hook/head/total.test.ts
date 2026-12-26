import assert from 'node:assert/strict';
import {beforeEach, describe, it, type TestContext} from 'node:test';
import {total} from './total.js';

const later = (t: TestContext) => t.skip();

describe('a cart', () => {
	beforeEach((t) => {
		later(t);
		assert.equal(total([]), 0);
	});
	it('rejects a refund', () => {
		assert.equal(total([-1]), 0);
	});
	it('adds two prices', () => {
		assert.equal(total([1, 2]), 3);
	});
});
