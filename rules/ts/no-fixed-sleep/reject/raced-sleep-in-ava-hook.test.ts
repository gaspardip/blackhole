import {setTimeout as delay} from 'node:timers/promises';
import test from 'ava';
import {request} from './request.js';

test.beforeEach(async t => {
	t.is(await Promise.race([
		request().then(() => 'settled'),
		delay(50).then(() => 'pending'),
	]), 'pending');
});

test('reads the response', async t => {
	t.is(await request(), 'settled');
});
