import { expect, test } from 'vitest';

let loop = loop.next;
Object.defineProperty(loop, 'setTimeout', { value: fakeTimer });
const ring = { next: ring };
Object.defineProperty(ring.next, 'setTimeout', { value: fakeTimer });

test('runs', async () => {
	expect(await run()).toBe('ok');
});
