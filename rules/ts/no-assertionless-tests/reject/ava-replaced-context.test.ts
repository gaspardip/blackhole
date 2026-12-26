import test from 'ava';
import {pretends} from './pretends.js';
import {parse} from './parse.js';

test('replaced by one that checks nothing', t => {
	[t] = [pretends];
	t.is(parse('1'), 1);
});

test('replaced before a helper gets it', t => {
	[t] = [pretends];
	isOne(t);
});

const isOne = t => {
	t.is(parse('1'), 1);
};

test('with a default', (t = pretends) => {
	t.is(parse('1'), 1);
});

test('planned after it was replaced', t => {
	[t] = [pretends];
	t.plan(1);
	t.pass();
});

test('planned on a default', (t = pretends) => {
	t.plan(1);
	t.pass();
});
