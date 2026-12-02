import test from 'ava';

test('constant is', t => {
	t.is(1, 1);
});
test('constant true', t => {
	t.true(true);
});
test('value against itself', t => {
	const value = compute();
	t.deepEqual(value, value);
});
test('reached without a plan', async t => {
	await run();
	t.pass();
});
test('message spread after the operands', t => {
	t.is(1, 1, ...messages());
});
test('operands from a readable spread', t => {
	t.is(...[1, 1]);
});
test('plan written, never called', async t => {
	t['plan'] = 1;
	await run();
	t.pass();
});
