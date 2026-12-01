import test from 'ava';
import {parse} from './parse.js';

test('reads a number', t => {
	t.is(parse('1'), 1);
});

test('rejects a word', function (context) {
	context.throws(() => parse('one'));
});
