import { expect, test } from 'vitest';

let root = globalThis;
root = globalThis;
const either = typeof window !== 'undefined' ? window : globalThis;
const holder = { root: globalThis };
Object.defineProperty(root, 'setTimeout', { get: () => fakeTimer });
Object.defineProperty(either, 'setTimeout', { get: () => fakeTimer });

test('waits through aliases of the global object', async () => {
	await new Promise<void>(r => { root[getKey()](r, 100); });
	await new Promise<void>(r => { either[getKey()](r, 100); });
	await new Promise<void>(r => { holder.root[getKey()](r, 100); });
	expect(await run()).toBe('ok');
});
