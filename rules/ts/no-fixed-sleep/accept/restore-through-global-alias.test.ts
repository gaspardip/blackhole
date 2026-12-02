import { afterEach, expect, test, vi } from 'vitest';

const root = globalThis;
const originalSetTimeout = root.setTimeout;
const { clearTimeout: originalClearTimeout } = root;

afterEach(() => {
	root.setTimeout = originalSetTimeout;
	root.clearTimeout = originalClearTimeout;
});

test('advances fake timers', async () => {
	vi.useFakeTimers();
	await vi.advanceTimersByTimeAsync(100);
	expect(await run(root.performance)).toBe('ok');
});
