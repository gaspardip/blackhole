import {setTimeout as delay} from 'node:timers/promises';
import assert from 'node:assert';
import {test} from 'node:test';
import {connect, connected} from './connect.js';

test('connects in time', async () => {
	const markers = {make: Symbol};
	markers.make = () => assert.fail('timed out');
	await Promise.race([connect(), delay(1000).then(() => markers.make())]);
	assert.ok(connected());
});
