const hideout = {};
const root = globalThis;
const saved = root.setTimeout;
with ({ root: hideout }) {
	root.setTimeout = saved;
}
test('x', async () => { await work(); expect(done()).toBe(true); });
