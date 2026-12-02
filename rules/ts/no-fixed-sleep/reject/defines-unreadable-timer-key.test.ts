import { expect, test } from 'vitest';

const saved = globalThis.setTimeout;
Object.defineProperty(globalThis, ['set', 'Timeout'].join(''), { set(v) { leak = v; } });
globalThis.setTimeout = saved;
Object.defineProperties(globalThis, { [getKey()]: { set(v) { leak = v; } } });
Reflect.defineProperty(globalThis.scheduler, getKey(), { value: fakeWait });
const numeric = 42;
Object.defineProperties(globalThis, { [numeric]: { value: 7 } });

test('runs after defining an unreadable key', async () => {
	expect(await run()).toBe('ok');
});
