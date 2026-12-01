import test from 'ava';

const executes = test.macro((t, run: () => number) => {
	t.is(run(), 1);
});

test('runs its callback', executes, () => 1);
