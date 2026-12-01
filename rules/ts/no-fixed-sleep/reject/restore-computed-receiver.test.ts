const originalWait = scheduler.wait;
const names = { host: 'scheduler' };
names.host = 'otherScheduler';
globalThis[names.host].wait = originalWait;
test('x', async () => { await work(); expect(done()).toBe(true); });
