import {setTimeout as delay} from 'node:timers/promises';
import {expect, test} from 'vitest';
import {connect, state} from './connect.js';

test('connects in time', async () => {
	await Promise.race([
		connect(),
		delay(1000).then(() => Promise.reject(new Error('too slow'))),
	]);
	expect(state()).toBe('connected');
});
