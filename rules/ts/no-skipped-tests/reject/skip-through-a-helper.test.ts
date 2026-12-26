import {beforeEach, describe, expect, test, type TestContext} from 'vitest';
import {total} from './total.js';

const off = (t: TestContext) => t.skip();
const offWhy = (why: string, {skip}: TestContext) => skip(why);
const deep = (t: TestContext) => off(t);
const helpers = {
	off(t: TestContext) {
		if (process.platform === 'win32') t.skip();
	},
};
const run = (skip: () => void) => skip();
const body = (t: TestContext) => {
	t.skip();
	expect(total([])).toBe(0);
};

test('helper 1', (t) => {
	off(t);
});
test('helper 2', (t) => {
	off(t);
});
test('second parameter 1', (t) => {
	offWhy('slow', t);
});
test('second parameter 2', (t) => {
	offWhy('slow', t);
});
test('two deep 1', (t) => {
	deep(t);
});
test('two deep 2', (t) => {
	deep(t);
});
test('member 1', (t) => {
	helpers.off(t);
});
test('member 2', (t) => {
	helpers.off.call(null, t);
});
test('skip itself 1', ({skip}) => {
	run(skip);
});
test('skip itself 2', ({skip}) => {
	run(skip);
});
test('body 1', body);
test('body 2', body);
describe('hook 1', () => {
	beforeEach(off);
});
describe('hook 2', () => {
	beforeEach(off);
});

let kept: TestContext;
const bail = () => kept.skip();
beforeEach((t) => {
	kept = t;
});
test('kept context 1', () => {
	bail();
});
test('kept context 2', () => {
	bail();
});
