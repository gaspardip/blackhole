import { expect, test } from 'vitest';

const saved = globalThis.setTimeout;
Object.defineProperty(globalThis, 'setTimeout', { get: () => fakeTimer });
globalThis.setTimeout = saved;
Reflect.defineProperty(window, 'scheduler', { value: fakeScheduler });
Object.defineProperties(self, { unrelated: { value: 0 }, Bun: { value: fakeBun } });
const name = 'scheduler';
Object.defineProperty(globalThis[name], 'wait', { value: fakeWait });
const root = globalThis;
Object.defineProperty(root, 'setTimeout', { value: fakeTimer });

test('runs after installing timers', async () => {
	expect(await run()).toBe('ok');
});
