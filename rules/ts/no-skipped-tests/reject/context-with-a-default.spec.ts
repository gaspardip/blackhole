import {test, type TestInfo} from '@playwright/test';

const off = (info: TestInfo) => info.fixme();

test('given 1', ({page}, info) => {
	off(info);
});
test('given 2', ({page}, info = test.info()) => {
	off(info);
});
