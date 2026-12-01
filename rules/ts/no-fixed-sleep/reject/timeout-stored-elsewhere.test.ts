const originalSetTimeout = globalThis.setTimeout;
globalThis.queueTimer = originalSetTimeout;
test('x', async () => { await work(); expect(done()).toBe(true); });
