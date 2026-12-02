import { afterEach, expect, test, vi } from 'vitest';

const root = globalThis;
const originalSetTimeout = root.setTimeout;

class Counter {
	#count = 0;

	bump() {
		this.#count += 1;
		return this.#count;
	}
}

afterEach(() => {
	root.setTimeout = originalSetTimeout;
});

test('counts with fake timers', async () => {
	vi.useFakeTimers();
	await vi.advanceTimersByTimeAsync(100);
	expect(new Counter().bump()).toBe(1);
});
