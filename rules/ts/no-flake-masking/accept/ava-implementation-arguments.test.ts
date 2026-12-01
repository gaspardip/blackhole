import test from 'ava';
import {parse} from './parse.js';

const parses = test.macro((t, input: string, expected: number) => {
	t.is(parse(input), expected);
});

test('parses one', parses, '1', 1);

test('parses two', (t, input: string) => {
	t.is(parse(input), 2);
}, '2');
