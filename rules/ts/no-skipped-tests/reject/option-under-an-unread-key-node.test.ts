import assert from 'node:assert/strict';
import {test} from 'node:test';
import {key} from './options.js';
import {total} from '../src/total.js';

const off = (name) => ({name, [key]: true});
test(off('adds'), () => {
	assert.equal(total([1, 2]), 3);
});
