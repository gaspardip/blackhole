import { expect, test } from 'vitest';

test('waits through a global object reached from another', async () => {
	await new Promise((r) => globalThis.globalThis.setTimeout(r, 100));
	await new Promise((r) => window.self.setTimeout(r, 100));
	const root = globalThis.window;
	await new Promise((r) => root.setTimeout(r, 100));
	expect(await run()).toBe('ok');
});
