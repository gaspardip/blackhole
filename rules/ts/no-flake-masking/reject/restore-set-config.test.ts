const originalSetConfig = vi.setConfig;
vi.setConfig = originalSetConfig;
test('x', async () => { await work(); expect(done()).toBe(true); });
