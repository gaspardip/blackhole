import test from 'ava';
import {parse} from './parse.js';

const logs = test.macro((t, input: string) => {
	t.log(parse(input));
});

const prints = test.macro({
	exec(t, input: string) {
		t.log(parse(input));
	},
});

test('logs one', logs, '1');
test('prints one', prints, '1');
