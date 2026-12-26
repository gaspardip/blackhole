import test from 'ava';
import {check} from './macros.js';

const executes = test.macro((t, run: () => number) => {
	t.is(run(), 1);
});

test(executes, () => 1);
test({exec: check, title: () => 'runs'}, () => 1);
test(
	(t, run: () => number) => {
		t.is(run(), 1);
	},
	() => 1,
);
test('runs an imported check', {exec: check});
