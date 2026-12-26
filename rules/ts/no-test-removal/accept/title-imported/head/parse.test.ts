import test from 'ava';
import {parse} from './parse.js';
import {titles} from './titles.js';

test(titles.one, t => {
	t.is(parse('1'), 1);
});
