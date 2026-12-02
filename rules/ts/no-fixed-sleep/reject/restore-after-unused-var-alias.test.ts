var root = globalThis;
const hideout = {};
const saved = globalThis.setTimeout;
globalThis.root.globalThis = hideout;
globalThis.setTimeout = saved;
test('x', async () => { await work(); expect(done()).toBe(true); });
