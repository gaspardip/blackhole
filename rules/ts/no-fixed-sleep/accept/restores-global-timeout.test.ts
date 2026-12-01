import test from 'ava';

test.serial('restores the timer it found', async t => {
	const originalSetTimeout = globalThis.setTimeout;
	try {
		t.is(await run(), 'ok');
	} finally {
		globalThis.setTimeout = originalSetTimeout;
	}
});
