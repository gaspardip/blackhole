import { afterEach, beforeEach, expect, test } from 'vitest';

const hideout = {};
const saved = globalThis.setTimeout;
const settings = { key: 'unrelated' };

afterEach(() => {
	globalThis.setTimeout = saved;
});

beforeEach(() => {
	settings.key = 'globalThis';
	globalThis[settings.key] = hideout;
});

test('waits through the hideout', async () => {
	await new Promise((r) => hideout.setTimeout(r, 100));
	expect(await run()).toBe('ok');
});
