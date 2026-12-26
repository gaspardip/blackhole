import assert from 'node:assert/strict';
import test from 'node:test';
import {setTimeout as delay} from 'node:timers/promises';
import {server} from '../src/server.js';

test.describe('server', async () => {
	server.start();
	await delay(100);

	test('listens', () => {
		assert.equal(server.listening, true);
	});
});
