import assert from 'node:assert';
import {test} from 'node:test';
import {listen} from './listen.js';

test('listens on IPv6', async (t) => {
	let server;
	try {
		server = await listen('::1');
	} catch {
		t.skip('IPv6 is unavailable');
		return;
	}
	assert.equal(server.family, 'IPv6');
});
