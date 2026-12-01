import test from 'ava';
import {parse} from './parse.js';

const parses = test.macro({
	exec(t, input: string, expected: number) {
		t.is(parse(input), expected);
	},
	title: (provided = '', input: string) => `${provided} parses ${input}`.trim(),
});

test(parses, '1', 1);
