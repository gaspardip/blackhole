import test from 'ava';
import {parse} from './parse.js';

test('logs a number', t => {
	t.log(parse('1'));
});

const check = (t: {is(a: number, b: number): void}) => t.is(parse('1'), 1);

test('calls a helper context', () => {
	check({is() {}});
});
