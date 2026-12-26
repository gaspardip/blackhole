import {expect, test} from 'vitest';
import {total} from './total.js';

const checks = {
	adds() {
		expect(total([1, 2])).toBe(3);
	},
};
const bodies = {
	adds: () => {
		expect(total([1])).toBe(1);
	},
	subtracts: () => {
		checks.adds();
	},
};
const named = bodies.adds;

test('member', bodies.adds);
test('named', named);
test('helper in an object', bodies.subtracts);
test('helper called inline', () => {
	checks.adds();
});
