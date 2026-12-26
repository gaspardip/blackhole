import test from 'ava';
import {total} from './total.js';

const bodies = {
	adds: t => {
		t.log(total([1]));
	},
};
const exec = bodies.adds;

test('member', bodies.adds);
test('macro', test.macro({exec}));
test('named', exec);
