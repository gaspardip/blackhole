import {test, type TestContext} from 'node:test';
import {test as browser} from '@playwright/test';

type Run = () => void;
const add = (name: string, options: object, run: Run) => test(name, options, run);
const onDemand = (name: string, on: boolean, run: Run) => test(name, {skip: !on}, run);
const tools = () => ({
	off: () => browser.skip(),
	total: () => 3,
});
const workspace = (t: TestContext) => ({
	needsDocker: () => t.skip(),
	folder: 'cart',
});
const retry = (t: TestContext, left: number) => {
	if (left === 0) t.skip();
	else retry(t, left - 1);
};
const again = (left: number) => {
	if (left === 0) browser.skip();
	else again(left - 1);
};
const connect = (urls: string[], t?: TestContext) => {
	const bail = () => t?.skip();
	urls.filter((url) => !url).forEach(() => bail());
};

add('unread options 1', {timeout: 5}, () => {});
add('unread options 2', {timeout: 5}, () => {});
onDemand('unknown option 1', true, () => {});
onDemand('unknown option 2', true, () => {});
browser('set of helpers 1', () => {
	tools().total();
});
browser('set of helpers 2', () => {
	tools().total();
});
test('built on the context 1', (t) => {
	workspace(t).needsDocker();
});
test('built on the context 2', (t) => {
	workspace(t).folder.trim();
});
test('optional context 1', (t) => {
	connect([''], t);
});
test('optional context 2', () => {
	connect(['http://localhost']);
});
test('recursion', (t) => {
	retry(t, 3);
});
browser('bare recursion', () => {
	again(3);
});
test('one test', (t) => {
	const bail = () => t.skip();
	if (process.platform === 'win32') bail();
	if (process.platform === 'darwin') bail();
});
