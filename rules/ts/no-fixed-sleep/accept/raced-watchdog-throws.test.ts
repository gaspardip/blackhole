import {setTimeout as delay} from 'node:timers/promises';
import test from 'ava';
import {retry} from './retry.js';

test('retries within the deadline', async t => {
	const result = await Promise.race([
		retry(),
		delay(2000).then(() => {
			throw new Error('Retry took too long');
		}),
	]);
	t.is(result, 'ok');
});
