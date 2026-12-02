const hideout = {};
const { setTimeout: saved } = globalThis;
with ({ globalThis: hideout }) {
	globalThis.setTimeout = saved;
}
test('x', async () => { await work(); expect(done()).toBe(true); });
