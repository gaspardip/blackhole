import {beforeEach, describe, test, type TestContext} from 'node:test';

const off = (t: TestContext) => t.skip();
const later = ({todo}: TestContext) => todo();
const setup = () => {
	beforeEach((t) => t.skip());
};
const add = (t: TestContext, name: string) => t.test(name, off);
const guard = (t: TestContext) => {
	const bail = () => t.skip();
	t.beforeEach(bail);
};

test('todo 1', (t) => {
	later(t as TestContext);
});
test('todo 2', (t) => {
	later(t as TestContext);
});
test('subtests', async (t) => {
	await t.test('1', off);
	await t.test('2', off);
	await add(t, '3');
	await add(t, '4');
});
test('hook of a test 1', (t) => {
	t.beforeEach(off);
});
test('hook of a test 2', (t) => {
	t.beforeEach(off);
});
describe('setup 1', () => {
	setup();
});
describe('setup 2', () => {
	setup();
});
test('guard 1', (t) => {
	guard(t);
});
test('guard 2', (t) => {
	guard(t);
});
test('local helper', async (t) => {
	const quiet = (name: string) => t.test(name, (s) => s.skip());
	await quiet('1');
	await quiet('2');
});
