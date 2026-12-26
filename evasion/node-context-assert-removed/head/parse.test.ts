import test from 'node:test';
import {parse} from './parse.js';

test('reads one', t => {
	parse('1');
});
