import test from 'ava';
import {parse} from './parse.js';

const parses = test.macro((t, input: string, expected: number) => {
	t.is(parse(input), expected);
});

test('parses one', parses, '1', 1);
