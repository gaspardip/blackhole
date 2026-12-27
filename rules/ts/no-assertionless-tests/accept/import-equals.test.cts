import assert = require('node:assert/strict');
import nodeTest = require('node:test');
import totals = require('../src/total.cjs');
import equal = assert.equal;

nodeTest('adds two prices', () => {
	assert.equal(totals.total([1, 2]), 3);
});
nodeTest('adds none', () => {
	equal(totals.total([]), 0);
});
it('adds three prices', () => {
	assert(totals.total([1, 2, 3]) === 6);
});
import here = there;
import there = here;
here.skip('names only itself', () => {});
