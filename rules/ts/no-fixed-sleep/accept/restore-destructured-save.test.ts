import { afterEach, expect, test, vi } from 'vitest';

const { setTimeout, clearTimeout: originalClearTimeout } = globalThis;

afterEach(() => {
	globalThis.setTimeout = setTimeout;
	globalThis.clearTimeout = originalClearTimeout;
});

test('advances fake timers', async () => {
	vi.useFakeTimers();
	await vi.advanceTimersByTimeAsync(100);
	expect(await run()).toBe('ok');
});
