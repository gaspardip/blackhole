import test, {describe} from 'node:test';
import {suite} from './suite.js';
import {parse} from './parse.js';

test('the context has no expect', t => {
	t.expect(parse('1')).toBe(1);
});

test('compared with itself', t => {
	const value = parse('1');
	t.assert.deepEqual(value, value);
});

test('a subtest that asserts nothing', async t => {
	await t.test('inner', t => {
		t.diagnostic(parse('1'));
	});
});

test('a constant in a subtest', async t => {
	await t.test('inner', t => {
		t.assert.equal(1, 1);
	});
});

test('another test method', t => {
	suite.test('inner', inner => {
		inner.assert.equal(parse('1'), 1);
	});
});

test('another method of the context', async t => {
	await t.waitFor(inner => {
		inner.assert.equal(parse('1'), 1);
	});
});

describe('a suite', context => {
	test('whose context has no assert', () => {
		context.assert.equal(parse('1'), 1);
	});
});

test('only a plan', t => {
	t.plan(1);
	parse('1');
});

test('replaced before its subtest', async t => {
	[t] = [suite];
	await t.test('inner', inner => {
		inner.assert.equal(parse('1'), 1);
	});
});
