import { expect, test, vi } from 'vitest';

const saved = globalThis.setTimeout;
globalThis.setTimeout = saved;
const key = 'unrelated';
globalThis[key] = 1;
Object.defineProperty(globalThis, key, { value: 2 });
Reflect.defineProperty(window, 0, { value: 3 });
Object.defineProperties(self, { [key]: { value: 4 } });

function setLocalTimer(globalThis: { other: number }, name: 'other') {
	globalThis[name] = 5;
	Object.defineProperty(globalThis, 'setTimeout', { value: 6 });
}

test('advances fake timers', async () => {
	vi.useFakeTimers();
	await vi.advanceTimersByTimeAsync(100);
	expect(await run(globalThis[0], globalThis[key])).toBe('ok');
});
