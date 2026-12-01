const originalSetTimeout = globalThis.setTimeout;
window.setTimeout = originalSetTimeout;
test('x', async () => { await work(); expect(done()).toBe(true); });
