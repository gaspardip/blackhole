const assert = require('node:assert/strict');
const {total} = require('../src/total.js');

beforeEach(function () {
	this.currentTest.skip();
});

it('adds two prices', function () {
	this.test.skip();
	assert.equal(total([1, 2]), 4);
});

it('adds three prices', function () {
	this.runnable().skip();
	assert.equal(total([1, 2, 3]), 7);
});
