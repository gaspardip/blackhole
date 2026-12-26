import {test} from 'vitest';
import {parse} from './parse.js';

test('reads one', ({expect}) => {
	expect(parse('1')).toBe(1);
});
