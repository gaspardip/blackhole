const hideout = {};
const originalSetTimeout = globalThis.setTimeout;
const root = globalThis;
root.globalThis = hideout;
globalThis.setTimeout = originalSetTimeout;
test('x', async () => { await work(); expect(done()).toBe(true); });
