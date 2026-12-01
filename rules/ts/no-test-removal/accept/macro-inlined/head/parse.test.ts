import test from 'ava';
import {parse} from './parse.js';

test('parses one', t => {
	t.is(parse('1'), 1);
});
