import test from 'ava';

export default run => {
	test('leaves its callback to whoever imports it', async t => {
		await run(t);
	});
};
