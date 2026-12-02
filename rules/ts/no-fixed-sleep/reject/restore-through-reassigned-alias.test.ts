const hideout = {};
const originalSetTimeout = globalThis.setTimeout;
let root = globalThis;
root = hideout;
root.setTimeout = originalSetTimeout;
test('x', async () => { await work(); expect(done()).toBe(true); });
