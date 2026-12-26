import {beforeEach, test, type TestContext} from 'vitest';

let kept: TestContext;
const twice = (t: TestContext) => {
	kept.skip();
	t.skip();
};
const off = (t: TestContext) => t.skip();
const later = test.skip;

beforeEach((t) => {
	kept = t;
});
test('called', (t) => {
	twice(t);
});
test('body', twice);
test('skipped once', off);
later('skipped twice', off);
