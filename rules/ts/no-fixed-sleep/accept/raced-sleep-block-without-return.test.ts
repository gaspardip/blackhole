import {setTimeout as delay} from 'node:timers/promises';
import test from 'ava';
import {count} from './count.js';

test('counts in time', async t => {
	t.is(await Promise.race([
		count(),
		delay(1000).then(() => {
			7;
		}),
	]), 7);
});
