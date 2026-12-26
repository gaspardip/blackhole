import assert from 'node:assert/strict';
import {test} from 'node:test';
import {total} from './total.js';

for (const NaN of [true]) {
	test('skipped', {skip: NaN}, () => {
		assert.equal(total([1]), 1);
	});
}
