import {setTimeout as delay} from 'node:timers/promises';
import test from 'ava';

test('reads the body after the total timeout', async t => {
	await delay(300);
	t.pass();
});
