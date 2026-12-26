import assert from 'node:assert/strict';
import test from 'node:test';

test({
	name: 'adds two',
	fn: (t) => {
		t.skip();
		assert.equal(total([1, 2]), 4);
	},
});
