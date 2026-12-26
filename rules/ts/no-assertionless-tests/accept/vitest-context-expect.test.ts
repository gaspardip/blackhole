import {test} from 'vitest';
import {parse} from './parse.js';

test('member of the context', context => {
	context.expect(parse('1')).toBe(1);
});

test('taken out in the parameter list', ({expect}) => {
	expect.soft(parse('1')).not.toBe(2);
});

test('under another name', {concurrent: true}, ({expect: check}) => {
	check(parse('1')).toBe(1);
});

test('taken out in the body', context => {
	const {expect} = context;
	expect(parse('1')).toBe(1);
});

test.for([1, 2])('after the row', (row, {expect}) => {
	expect(parse(String(row))).toBe(row);
});

const paged = test.extend({page: 1});

paged('from an extended test', ({expect, page}) => {
	expect(parse('1')).toBe(page);
});

const isOne = (label, expect) => {
	expect(parse(label)).toBe(1);
};

const readsBoth = ({expect}) => {
	isOne('1', expect);
	isOne('one', expect);
};

test('through a helper of a helper', context => {
	readsBoth(context);
});

const readsGiven = ({expect} = {}) => {
	expect(parse('1')).toBe(1);
};

test('through a helper with a default', context => {
	readsGiven(context);
});
