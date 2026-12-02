import { afterEach, expect, test, vi } from 'vitest';

const saved = globalThis.setTimeout;
globalThis.settings = { delay: 0 };
(globalThis as typeof globalThis & { ready: boolean }).ready = true;
const browser = typeof window !== 'undefined';

function swap(window: Window, replacement: Window) {
	window = replacement;
	return window;
}

afterEach(() => {
	globalThis.setTimeout = saved;
});

test('advances fake timers', async () => {
	vi.useFakeTimers();
	await vi.advanceTimersByTimeAsync(100);
	const windows = [swap(document.defaultView, document.defaultView)];
	for (const globalThis of windows) {
		expect(await run(globalThis, browser)).toBe('ok');
	}
});
