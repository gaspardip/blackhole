import { expect, test, vi } from 'vitest';

test('advances fake timers', async () => {
	var root = globalThis;
	var { setTimeout: originalSetTimeout } = root;
	vi.useFakeTimers();
	await vi.advanceTimersByTimeAsync(100);
	root.setTimeout = originalSetTimeout;
	expect(vi.getTimerCount()).toBe(0);
});
