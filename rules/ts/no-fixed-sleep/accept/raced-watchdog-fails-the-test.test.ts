import {setTimeout as delay} from 'node:timers/promises';
import test from 'ava';
import {connect, connected} from './connect.js';

test('connects in time', async t => {
	await Promise.race([connect(), delay(1000).then(() => t.fail('too slow'))]);
	t.true(connected());
});
