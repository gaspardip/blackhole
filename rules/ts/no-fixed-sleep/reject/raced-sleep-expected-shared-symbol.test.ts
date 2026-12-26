import {setTimeout as delay} from 'node:timers/promises';
import test from 'ava';
import {request} from './request.js';

const pending = Symbol('pending');

test('leaves the request pending', async t => {
	t.is(await Promise.race([request().then(() => 'settled'), delay(50).then(() => pending)]), pending);
});
