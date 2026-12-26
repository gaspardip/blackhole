import {test} from 'vitest';
import {parse} from './parse.js';

test('reads one', ({expect}) => {
	parse('1');
});
