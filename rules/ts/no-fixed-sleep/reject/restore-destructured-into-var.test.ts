var { setTimeout: saved } = globalThis;
globalThis.saved = (r) => later(r);
globalThis.setTimeout = saved;
test('x', async () => { await work(); expect(done()).toBe(true); });
