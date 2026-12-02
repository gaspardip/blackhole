import { expect, test } from 'vitest';

const hideout = {};
const holder = { current: globalThis };
for (let round = 0; round < 2; round += 1) {
	const root = holder.current;
	if (round === 0) {
		var saved = root.setTimeout;
		holder.current = hideout;
	} else {
		root.setTimeout = saved;
	}
}

test('x', async () => {
	await work();
	expect(done()).toBe(true);
});
