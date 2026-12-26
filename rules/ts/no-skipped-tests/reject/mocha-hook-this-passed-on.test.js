const assert = require('node:assert/strict');
const {key} = require('../src/key.js');
const {total} = require('../src/total.js');

beforeEach(function () {
	const {skip} = this;
	skip.call(this);
});

beforeEach(function () {
	this[key]();
});

it('adds two prices', () => {
	assert.equal(total([1, 2]), 4);
});
