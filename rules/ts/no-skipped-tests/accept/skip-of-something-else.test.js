const assert = require('node:assert/strict');
const {setup} = require('./setup.js');
const {total} = require('../src/total.js');

setup(function () {
	this.skip();
});

beforeEach(function () {
	this.cursor.skip(10);
	this.rows().skip(2);
});

it('adds the prices of a page', function () {
	assert.equal(total(this.cursor.next()), 3, this.test.fullTitle());
});
