import { afterEach, expect, test } from 'vitest';

const originalSetTimeout = globalThis.setTimeout;

afterEach(() => {
	(globalThis.setTimeout = originalSetTimeout);
});

test('restores the timer in parentheses', async () => {
	expect(await run()).toBe('ok');
});
