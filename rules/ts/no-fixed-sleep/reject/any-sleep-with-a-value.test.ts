import {setTimeout as delay} from 'node:timers/promises';
import assert from 'node:assert/strict';
import {test} from 'node:test';
import {poll} from './poll.js';

test('stays idle', async () => {
	const state = await Promise.any([poll(), delay(20).then(() => 'idle')]);
	assert.equal(state, 'idle');
});
