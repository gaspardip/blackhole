import test from 'ava';
import {total} from './total.js';

const bodies = {
	adds: t => {
		t.is(total([1]), 1);
	},
};

test('member', bodies.adds);
