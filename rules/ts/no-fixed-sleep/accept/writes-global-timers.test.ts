import { expect, test } from 'vitest';

globalThis.setTimeout = recordingTimer;
window['setTimeout'] = recordingTimer;
globalThis.Bun = bunShim;
scheduler.wait = fakeWait;
setTimeout = fakeTimer;

test('runs with replaced timers', async () => {
	expect(await run()).toBe('ok');
});
