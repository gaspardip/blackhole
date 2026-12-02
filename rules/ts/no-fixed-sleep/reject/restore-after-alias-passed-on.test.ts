const originalSetTimeout = globalThis.setTimeout;
const root = globalThis;
point(root);
globalThis.setTimeout = originalSetTimeout;
test('x', async () => { await work(); expect(done()).toBe(true); });
