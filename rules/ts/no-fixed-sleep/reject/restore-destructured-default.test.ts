const { setTimeout = fakeTimer } = globalThis;
globalThis.setTimeout = setTimeout;
test('x', async () => { await work(); expect(done()).toBe(true); });
