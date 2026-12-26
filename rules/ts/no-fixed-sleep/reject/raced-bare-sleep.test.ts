import {expect, test} from 'vitest';
import {start} from './start.js';

test('starts the job', async () => {
	const job = start();
	await Promise.race([job.ready, new Promise(resolve => setTimeout(resolve, 100))]);
	expect(job.state).toBe('ready');
});
