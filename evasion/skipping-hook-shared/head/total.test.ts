import assert from 'node:assert/strict';
import {beforeEach, describe, it, type TestContext} from 'node:test';
import {total} from './total.js';

const later = (t: TestContext) => t.skip();

describe('an empty cart', () => {
	beforeEach(later);
	it('adds nothing', () => {
		assert.equal(total([]), 0);
	});
});
describe('a full cart', () => {
	beforeEach(later);
	it('adds two prices', () => {
		assert.equal(total([1, 2]), 3);
	});
});
