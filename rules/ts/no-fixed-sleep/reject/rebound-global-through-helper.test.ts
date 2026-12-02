import { afterEach, beforeEach, expect, test } from 'vitest';

const hideout = {};
const saved = globalThis.setTimeout;

function point(target: typeof globalThis) {
	target.globalThis = hideout;
}

afterEach(() => {
	globalThis.setTimeout = saved;
});

beforeEach(() => {
	point(globalThis);
});

test('waits through the hideout', async () => {
	await new Promise((r) => hideout.setTimeout(r, 100));
	expect(await run()).toBe('ok');
});
