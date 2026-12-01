import {setTimeout as delay} from 'node:timers/promises';
import test from 'ava';
import {request} from './request.js';

test('times out the request', async t => {
	t.is(await Promise.race([
		request().catch(() => 'timed out'),
		delay(2000).then(() => 'still pending'),
	]), 'timed out');
});
