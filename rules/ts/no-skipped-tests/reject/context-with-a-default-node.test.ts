import {test, type TestContext} from 'node:test';

const never = {} as TestContext;
const off = (t: TestContext) => t.skip();
const guard = (t = never) => {
	const bail = () => t.skip();
	t.beforeEach(bail);
};

test('subtests', async (t = never) => {
	await t.test('1', off);
	await t.test('2', (s = never) => {
		off(s);
	});
});
test('hook', (t = never) => {
	t.beforeEach(off);
});
test('guard 1', guard);
test('guard 2', guard);
