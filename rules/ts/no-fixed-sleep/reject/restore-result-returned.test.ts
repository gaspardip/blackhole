const originalSetTimeout = globalThis.setTimeout;
const timer = () => (globalThis.setTimeout = originalSetTimeout);
test('x', async () => { await work(); expect(done()).toBe(true); });
