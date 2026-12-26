import {test, type TestInfo} from '@playwright/test';

const off = (info: TestInfo) => info.fixme();
const later = (info: TestInfo) => info.skip();
const broken = (info: TestInfo) => info.fail();
const bare = () => test.skip();
const quoted = async () => {
	await (async () => {
		test.info().skip();
	})();
};

test('info 1', ({page}, info) => {
	off(info);
});
test('info 2', ({page}, info) => {
	off(info);
});
test('bare 1', () => {
	bare();
});
test('bare 2', () => {
	bare();
});
test('nested 1', async () => {
	await quoted();
});
test('nested 2', async () => {
	await quoted();
});
test.describe('hook 1', () => {
	test.beforeEach(bare);
});
test.describe('hook 2', () => {
	test.beforeEach(bare);
});
test('skip 1', ({page}, info) => {
	later(info);
});
test('skip 2', ({page}, info) => {
	later(info);
});
test('fail 1', ({page}, info) => {
	broken(info);
});
test('fail 2', ({page}, info) => {
	broken(info);
});
test('step', async () => {
	await test.step('1', bare);
});
