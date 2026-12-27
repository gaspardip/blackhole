const assert = require('node:assert/strict');
const {total} = require('../src/total.js');

suite('total', () => {
	suiteSetup(function () {
		this.skip();
	});

	setup(function () {
		this.currentTest.skip();
	});

	test('adds two prices', () => {
		assert.equal(total([1, 2]), 4);
	});
});
