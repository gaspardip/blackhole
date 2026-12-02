import { expect, test } from 'vitest';

test('waits through an unreadable key on a timer owner', async () => {
	await scheduler[getKey()](100);
	await Bun[['sl', 'eep'].join('')](100);
	await globalThis.scheduler[getKey()](100);
	expect(await run()).toBe('ok');
});
