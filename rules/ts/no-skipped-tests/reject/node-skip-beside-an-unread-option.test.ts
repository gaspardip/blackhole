import assert from 'node:assert/strict';
import test, {beforeEach} from 'node:test';

beforeEach(
	(t) => {
		t.skip();
	},
	{fn() {}},
);
test(
	'adds two',
	(t) => {
		t.skip();
		assert.equal(total([1, 2]), 4);
	},
	{fn() {}},
);
