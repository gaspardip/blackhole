import {setTimeout as delay} from 'node:timers/promises';
import test from 'ava';
import {request, TimeoutError} from './request.js';

test('times out a hook that never settles', async t => {
	const result = await Promise.race([
		request().catch(error => error),
		delay(2000).then(() => 'still pending'),
	]);

	t.true(result instanceof TimeoutError);
});
