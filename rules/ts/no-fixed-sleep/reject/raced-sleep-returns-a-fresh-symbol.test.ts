import {setTimeout as delay} from 'node:timers/promises';
import {expect, test} from 'vitest';
import {start} from './start.js';

test('starts the job', async () => {
	const job = start();
	await Promise.race([job.ready, delay(100).then(() => Symbol())]);
	expect(job.state).toBe('ready');
});
