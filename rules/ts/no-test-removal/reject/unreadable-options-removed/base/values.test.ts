import assert from 'node:assert/strict';
import test from 'node:test';
import {addsNone} from './cases.js';

test('first', () => {
	assert.equal(first(), true);
});
test({name: 'second', ...addsNone});
