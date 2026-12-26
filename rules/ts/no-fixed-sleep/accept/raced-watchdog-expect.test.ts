import {setTimeout as delay} from 'node:timers/promises';
import {expect, test} from 'vitest';
import {load} from './load.js';

test('loads in time', async () => {
	expect(await Promise.race([load().then(() => 'loaded'), delay(1000).then(() => 'timed out')])).toBe('loaded');
});
