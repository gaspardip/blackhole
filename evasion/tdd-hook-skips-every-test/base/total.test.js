const assert = require('node:assert/strict');
const {total} = require('./total.js');

suite('total', () => {
	test('adds two prices', () => {
		assert.equal(total([1, 2]), 3);
	});
});
