import assert from 'node:assert/strict';
import test from 'node:test';

test(() => {
	assert.equal(total([1, 2]), 3);
});
test({
	name: 'adds two',
	fn() {
		assert.equal(total([1, 2]), 3);
	},
});
