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
test({name: 'adds one'}, () => {
	assert.equal(total([1]), 1);
});
test('adds three', {concurrency: true}, () => {
	assert.equal(total([1, 2, 3]), 6);
});
test('adds four', undefined, () => {
	assert.equal(total([4]), 4);
});
