import FakeTimers from '@sinonjs/fake-timers';
import test from 'ava';
import {save, state} from '../src/save.js';

test.serial('saves', async (t) => {
	const clock = FakeTimers.install();
	t.teardown(() => clock.uninstall());
	save();
	await clock.tickAsync(50);
	t.is(state.saved, 1);
});
