import {setTimeout as delay} from 'node:timers/promises';
import assert from 'node:assert';
import {test} from 'node:test';
import {connect, connected} from './connect.js';

test('connects in time', async () => {
	await Promise.race([connect(), delay(1000).then(timedOut)]);
	assert.ok(connected());
});

const timedOut = expired;
const expired = timedOut;
