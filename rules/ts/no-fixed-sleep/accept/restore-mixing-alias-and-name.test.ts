import { afterEach, expect, test, vi } from 'vitest';

const root = globalThis;
const originalSetTimeout = globalThis.setTimeout;
const originalWait = root.scheduler.wait;

afterEach(() => {
	root.setTimeout = originalSetTimeout;
	globalThis.scheduler.wait = originalWait;
});

test('advances fake timers', async () => {
	vi.useFakeTimers();
	await vi.advanceTimersByTimeAsync(100);
	expect(vi.getTimerCount()).toBe(0);
});
