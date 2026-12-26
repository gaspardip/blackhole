import test from 'node:test';
import {parse} from './parse.js';

test('member of the context', t => {
	t.assert.equal(parse('1'), 1);
});

test('taken out in the parameter list', ({assert: check}) => {
	check.equal(parse('1'), 1);
});

test('taken out twice in the body', t => {
	const {assert} = t;
	const {equal} = assert;
	equal(parse('1'), 1);
});

test('in a subtest', async t => {
	await t.test('of a subtest', async t => {
		await t.test('inner', {timeout: 100}, ({assert}) => {
			assert.equal(parse('1'), 1);
		});
	});
});

const reads = async (t, label) => {
	await t.test(label, inner => {
		inner.assert.equal(parse(label), 1);
	});
};

test('in a subtest of a helper', async t => {
	await reads(t, 'one');
});

test('in a hook of a subtest', async t => {
	t.beforeEach(inner => {
		inner.assert.equal(parse('1'), 1);
	});
	await t.test('inner', () => {});
});

test('in the options of a subtest', async t => {
	await t.test('inner', {
		fn: inner => {
			inner.assert.equal(parse('1'), 1);
		},
	});
});
