import assert from 'node:assert/strict';
import {test} from 'node:test';
import {total} from '../src/total.js';

const patient = (name) => ({name, timeout: 60_000});
test(patient('adds'), () => {
	assert.equal(total([1, 2]), 3);
});
