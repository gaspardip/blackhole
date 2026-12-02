import {setTimeout as delay} from 'node:timers/promises';
import {expect, test} from 'vitest';
import {load} from './load.js';

test('keeps loading', async () => {
	expect(await Promise.race([load().then(() => 'loaded'), delay(10).then(() => 'loading')])).toBe('loading');
});
