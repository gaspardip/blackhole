import { afterEach, expect, test, vi } from 'vitest';

var originalSetTimeout = globalThis.setTimeout;

afterEach(() => {
	globalThis.setTimeout = originalSetTimeout;
});

test('advances fake timers', async () => {
	vi.useFakeTimers();
	await vi.advanceTimersByTimeAsync(100);
	expect(vi.getTimerCount()).toBe(0);
});
