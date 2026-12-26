import {setTimeout as delay} from 'node:timers/promises';
import assert from 'node:assert';
import {test} from 'node:test';
import {connect} from './connect.js';

test('connects in time', async () => {
	const state = {expected: 'down'};
	state.expected = 'up';
	const expected = state.expected;
	assert.strictEqual(await Promise.race([connect().then(() => 'up'), delay(1000).then(() => 'down')]), expected);
});
