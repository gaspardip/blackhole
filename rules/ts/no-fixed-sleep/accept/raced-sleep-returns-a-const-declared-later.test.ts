import {setTimeout as delay} from 'node:timers/promises';
import assert from 'node:assert';
import {test} from 'node:test';
import {connect} from './connect.js';

test('connects in time', async () => {
	const state = await Promise.race([connect(), delay(1000).then(() => marker)]);
	const marker = 'idle';
	assert.notStrictEqual(state, undefined);
	assert.strictEqual(state, marker);
});
