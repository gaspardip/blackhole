import test from 'node:test';
import {parse} from './parse.js';

test('reads one', t => {
	t.assert.equal(parse('1'), 1);
});
