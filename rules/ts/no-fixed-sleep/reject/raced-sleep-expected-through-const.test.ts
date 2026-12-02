import {setTimeout as delay} from 'node:timers/promises';
import test from 'ava';
import {request} from './request.js';

test('leaves the request pending', async t => {
	const expected = 'pending';
	t.is(await Promise.race([
		request().then(() => 'settled'),
		delay(50).then(() => 'pending'),
	]), expected);
});
