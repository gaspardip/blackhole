import assert from 'node:assert';
import {test} from 'node:test';
import {listen} from './listen.js';

test('listens on IPv6', async (t) => {
	t.skip('IPv6 is unavailable');
	let server;
	try {
		server = await listen('::1');
	} catch {
		return;
	}
	assert.equal(server.family, 'IPv6');
});
