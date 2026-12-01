const originalSetTimeout = globalThis.setTimeout;
const names = { timer: 'setTimeout' };
names.timer = 'queueTimer';
globalThis[names.timer] = originalSetTimeout;
test('x', async () => { await work(); expect(done()).toBe(true); });
