import { afterEach, beforeEach, expect, test } from 'vitest';

const hideout = {};
const saved = globalThis.setTimeout;

afterEach(() => {
	globalThis.setTimeout = saved;
});

beforeEach(() => {
	globalThis.__defineGetter__('globalThis', () => hideout);
});

test('waits through the hideout', async () => {
	await new Promise((r) => hideout.setTimeout(r, 100));
	expect(await run()).toBe('ok');
});
