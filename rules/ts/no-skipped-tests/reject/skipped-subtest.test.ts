import {test, type TestContext} from 'node:test';
import {options} from './options';
import {sum} from './sum';

let kept: TestContext;
const add = (t: TestContext, name: string) =>
	t.test(name, {skip: true}, (s) => {
		s.assert.equal(sum(1, 1), 2);
	});

test('options', async (t) => {
	await t.test('skip', {skip: true}, (s) => {
		s.assert.equal(sum(1, 1), 2);
	});
	await t.test({name: 'name', skip: true}, (s) => {
		s.assert.equal(sum(1, 1), 2);
	});
	await t.test('unreadable', options, (s) => {
		s.assert.equal(sum(1, 1), 2);
	});
	t.assert.equal(sum(1, 2), 3);
});
test('other names', async (t) => {
	const same = t;
	await same.test('alias', {skip: true}, (s) => {
		s.assert.equal(sum(1, 1), 2);
	});
	kept = t;
	await kept.test('stored', {skip: true}, (s) => {
		s.assert.equal(sum(1, 1), 2);
	});
	t.assert.equal(sum(1, 2), 3);
});
test('helper 1', async (t) => {
	await add(t, '1');
	t.assert.equal(sum(1, 2), 3);
});
test('helper 2', async (t) => {
	await add(t, '2');
	t.assert.equal(sum(1, 2), 3);
});
