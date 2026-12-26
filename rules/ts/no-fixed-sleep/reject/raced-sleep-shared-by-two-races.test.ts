import {setTimeout as delay} from 'node:timers/promises';
import {expect, test} from 'vitest';
import {start} from './start.js';

test('starts and stops the job', async () => {
	const job = start();
	const settled = delay(100);
	await Promise.race([job.ready, settled]);
	await Promise.race([job.stopped, settled]);
	expect(job.state).toBe('stopped');
});
