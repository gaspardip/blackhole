import { expect, test } from 'vitest';

test('waits through an unreadable global key', async () => {
	await new Promise<void>(r => { globalThis[['set', 'Timeout'].join('')](r, 100); });
	const root = globalThis;
	await new Promise<void>(r => { root[getKey()](r, 100); });
	globalThis[getKey()] = setTimeout;
	expect(await run()).toBe('ok');
});
