import test from 'ava';
import {parse} from './parse.js';

const isOne = (label: string, context: {is(a: number, b: number): void}) => {
	context.is(parse(label), 1);
};

function readsBoth(t) {
	isOne('1', t);
	isOne('one', t);
}

const checks = {
	reads(t, label: string, expected: number) {
		t.is(parse(label), expected);
	},
};

test('through a helper', t => {
	isOne('1', t);
});

test('through a helper of a helper', t => {
	const context = t;
	readsBoth(context);
});

test('through a helper in an object', t => {
	checks.reads(t, '2', 2);
});
