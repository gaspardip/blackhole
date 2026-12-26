import assert from 'node:assert/strict';
import test from 'node:test';
import {save, state} from '../src/save.js';

test.before(async () => {
	await new Promise((resolve) => setTimeout(resolve, 50));
});

test('saves', async () => {
	save();
	await new Promise((resolve) => setTimeout(resolve, 50));
	assert.equal(state.saved, 1);
});
