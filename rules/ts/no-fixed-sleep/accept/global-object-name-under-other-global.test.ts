import { expect, test } from 'vitest';

test('uses a fake clock kept under a global', async () => {
	await new Promise((r) => globalThis.clock.self.setTimeout(r, 100));
	globalThis.globalThis.clearTimeout(handle);
	expect(await run()).toBe('ok');
});
