const hideout = {};
var root = globalThis;
const saved = globalThis.setTimeout;
globalThis.root = hideout;
root.setTimeout = saved;
test('x', async () => { await work(); expect(done()).toBe(true); });
