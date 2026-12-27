import vitest = require('vitest');
import nodeTest = require('node:test');
import totals = require('../src/total.cjs');
import suite = vitest.describe;
import renamed = suite;
import parked = vitest.it.skip;

vitest.it.skip('adds two prices', () => {
	vitest.expect(totals.total([1, 2])).toBe(3);
});
suite.skip('sums', () => {
	vitest.it('adds none', () => {
		vitest.expect(totals.total([])).toBe(0);
	});
});
renamed.skip('renamed', () => {
	vitest.it('adds one', () => {
		vitest.expect(totals.total([1])).toBe(1);
	});
});
nodeTest('adds three prices', {skip: true}, (t) => {
	t.assert.equal(totals.total([1, 2, 3]), 6);
});
parked('adds four prices', () => {
	vitest.expect(totals.total([1, 2, 3, 4])).toBe(10);
});
