import {beforeEach, describe, test, type TestContext} from 'vitest';

const never = {skip: () => {}} as unknown as TestContext;
const off = (t: TestContext) => t.skip();
const offOr = (t: TestContext = never) => t.skip();
const run = (skip: () => void) => skip();

test('given 1', (t) => {
	off(t);
});
test('given 2', (t = never) => {
	off(t);
});
test('skip itself 1', ({skip}) => {
	run(skip);
});
test('skip itself 2', ({skip} = never) => {
	run(skip);
});
test('called', (t) => {
	offOr(t);
});
test('body', offOr);
describe('hook 1', () => {
	beforeEach(offOr);
});
describe('hook 2', () => {
	beforeEach(offOr);
});
test('put aside', (t) => {
	t ??= never;
	off(t);
});
