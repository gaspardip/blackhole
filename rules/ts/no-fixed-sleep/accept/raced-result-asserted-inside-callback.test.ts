import {setTimeout as delay} from 'node:timers/promises';
import assert from 'node:assert';
import {test} from 'node:test';
import {connect} from './connect.js';

test('connects in time', async () => {
	const result = await Promise.race([connect().then(() => 'up'), delay(1000).then(() => 'timeout')]);
	assert.throws(() => assert.equal(result, 'timeout'));
});
