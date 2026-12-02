import test from 'ava';
import assert from 'node:assert';

test('hook reached', async t => {
	t.plan(1);
	await run({
		onDone() {
			t.pass();
		},
	});
});
test('values the code produced', t => {
	const value = compute();
	t.is(value, 1);
	t.true(check(value));
	t.not(value, other());
});
test('flag the callback set', async t => {
	let called = false;
	await run({
		onDone() {
			called = true;
		},
	});
	t.true(called);
});
test('plan through an alias', async t => {
	const context = t;
	context.plan(1);
	await run(() => t.pass());
});
test('plan through a computed key', async t => {
	t['plan'](1);
	await run(() => t.pass());
});
test('state the code changed', async t => {
	const state = {ready: false, count: 0};
	await start(state);
	t.true(state.ready);
	const before = state.count;
	bump(state);
	const after = state.count;
	t.not(after, before);
});
test('plan through a detached method', async t => {
	const plan = t.plan;
	plan(1);
	await run(() => t.pass());
});
test('operands the code changed after declaring them', t => {
	const args: [number, number] = [1, 1];
	args[1] = compute();
	t.is(...args);
	assert.equal(...args);
});
test('plan through an assert-named alias', async t => {
	const assertCount = t.plan;
	assertCount(1);
	await run(() => t.pass());
});
test('applied operands the code changed', () => {
	const operands = [assert, [1, 1]];
	operands[1] = [compute(), 1];
	assert.equal.apply(...operands);
});
