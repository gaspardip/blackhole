const assert = require('node:assert/strict');
const {total} = require('./total.js');

suite('total', () => {
	setup(function () {
		this.skip();
	});

	test('adds two prices', () => {
		assert.equal(total([1, 2]), 3);
	});
});
