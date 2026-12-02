import assert from 'node:assert';
import {test, expect} from 'vitest';

test('state the code changed', async () => {
	const state = {ready: false, count: 0};
	await start(state);
	expect(state.ready).toBe(true);
	const before = state.count;
	bump(state);
	const after = state.count;
	assert.notEqual(after, before);
	expect(after).not.toBe(before);
});
