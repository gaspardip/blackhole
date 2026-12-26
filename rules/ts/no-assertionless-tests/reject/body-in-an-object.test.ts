import {test} from 'vitest';
import {total} from './total.js';

const bodies = {
	adds: () => {
		total([1]);
	},
	subtracts() {
		total([-1]);
	},
};
const named = bodies.adds;
const again = named;

test('member', bodies.adds);
test('method', bodies.subtracts);
test('quoted', bodies['adds']);
test('named', named);
test('named twice', again);
