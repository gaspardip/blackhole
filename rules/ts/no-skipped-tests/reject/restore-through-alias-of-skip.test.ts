import { expect, test } from 'vitest';

const root = { setTimeout: test.skip };
const saved = root.setTimeout;
root.setTimeout = saved;

test('x', async () => {
	await work();
	expect(done()).toBe(true);
});
