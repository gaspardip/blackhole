import {setTimeout as delay} from 'node:timers/promises';
import {expect, test} from 'vitest';
import {start} from './start.js';

test('starts and settles', async () => {
	const job = start();
	const arms = [
		job.ready,
		delay(100).then(() => 'ready'),
		delay(200),
	];
	expect(await Promise.race(arms)).toBe('ready');
	await Promise.race(arms);
	expect(job.state).toBe('settled');
});
