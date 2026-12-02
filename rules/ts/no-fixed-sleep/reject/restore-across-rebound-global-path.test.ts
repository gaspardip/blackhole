const hideout = { wait: (ms: number) => later(ms) };
const before = globalThis.scheduler;
globalThis.scheduler = hideout;
const after = globalThis.scheduler;
const saved = before.wait;
after.wait = saved;
test('x', async () => { await work(); expect(done()).toBe(true); });
