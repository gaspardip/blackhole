import {test as play} from '@playwright/test';
import {beforeEach, test} from 'vitest';
import {createServer} from './server.js';
import {parse} from './parse.js';

test.each([1, 2])('a row is not the context', ({expect}) => {
	expect(parse('1')).toBe(1);
});

test('the second parameter is not the context', (_context, {expect}) => {
	expect(parse('1')).toBe(1);
});

test('the context has no assert', ({assert}) => {
	assert.equal(parse('1'), 1);
});

play('Playwright hands no expect', ({expect}) => {
	expect(parse('1')).toBe(1);
});

test('a constant beside a check', ({expect}) => {
	expect(parse('1')).toBe(1);
	expect(true).toBe(true);
});

test('no matcher', ({expect}) => {
	expect(parse('1'));
});

test('only the number of assertions', ({expect}) => {
	expect.assertions(1);
	parse('1');
});

const answers = (server, expect) => {
	server.expect(200);
	server.log(expect);
};

test('a helper that asserts nothing', ({expect}) => {
	answers(createServer(), expect);
});

beforeEach(({expect}) => {
	expect(parse('1')).toBe(1);
});

test('only the hook asserts', () => {
	parse('1');
});

const pretends = () => ({toBe: () => undefined});

test('replaced by one that checks nothing', ({expect}) => {
	[expect] = [pretends];
	expect(parse('1')).toBe(1);
});

it('a runner without contexts leaves the default', ({expect} = {expect: pretends}) => {
	expect(parse('1')).toBe(1);
});

test('replaced before a helper gets it', ({expect}) => {
	[expect] = [pretends];
	isOne(expect);
});

const isOne = expect => {
	expect(parse('1')).toBe(1);
};
