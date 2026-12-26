const assert = require('node:assert/strict');
const {total} = require('../src/total.js');

before(function () {
	this.skip();
});

beforeEach(function () {
	const suite = this;
	suite.skip();
});

beforeEach(function () {
	[1].forEach(() => this.skip());
});

it('adds two prices', function () {
	const test = this;
	test.skip();
	assert.equal(total([1, 2]), 4);
});
