const originalSetTimeout = globalThis.setTimeout;
const root = window;
root.setTimeout = originalSetTimeout;
test('x', async () => { await work(); expect(done()).toBe(true); });
