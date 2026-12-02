const { globalThis: root } = window;
const originalSetTimeout = globalThis.setTimeout;
globalThis.setTimeout = originalSetTimeout;
test('x', async () => { await work(); expect(done()).toBe(true); });
