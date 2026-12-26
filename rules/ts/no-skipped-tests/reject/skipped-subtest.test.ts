import {test, type TestContext} from 'node:test';
import {options} from './options';
import {sum} from './sum';

const slow = {skip: 'slow'};
const add = (t: TestContext, name: string) =>
	t.test(name, {skip: true}, (s) => {
		s.assert.equal(sum(1, 1), 2);
	});

test('options', async (t) => {
	await t.test('skip', {skip: true}, (s) => {
		s.assert.equal(sum(1, 1), 2);
	});
	await t.test('todo', {timeout: 9, todo: true}, (s) => {
		s.assert.equal(sum(1, 1), 2);
	});
	await t.test({name: 'name', skip: true}, (s) => {
		s.assert.equal(sum(1, 1), 2);
	});
	await t.test('stored', slow, (s) => {
		s.assert.equal(sum(1, 1), 2);
	});
	await t.test('condition', {skip: process.platform === 'win32'}, (s) => {
		s.assert.equal(sum(1, 1), 2);
	});
	await t.test('unreadable', options, (s) => {
		s.assert.equal(sum(1, 1), 2);
	});
	t.assert.equal(sum(1, 2), 3);
});
test('nested', async (t) => {
	await t.test('running', async (s) => {
		await s.test('skipped', {skip: true}, (r) => {
			r.assert.equal(sum(1, 1), 2);
		});
		s.assert.equal(sum(1, 2), 3);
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
