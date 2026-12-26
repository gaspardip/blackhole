import {setTimeout as delay} from 'node:timers/promises';
import {strict as assert} from 'node:assert';
import {test} from 'node:test';
import {request} from './request.js';

test('leaves the request pending', async () => {
	assert.equal(await Promise.race([request().then(() => 'settled'), delay(50).then(() => 'pending')]), 'pending');
});
