import test from 'ava';
import {check, imported} from './macros.js';

const executes = test.macro((t, run: () => number) => {
	t.is(run(), 1);
});

test(executes, () => 1);
test(imported, () => 1);
test('runs an imported check', {exec: check});
