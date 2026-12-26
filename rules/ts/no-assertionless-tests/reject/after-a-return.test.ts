import {describe, expect, test} from 'vitest';
import {total} from './total.js';

const off = true;
const on = false;
const check = () => {
	expect(total([1])).toBe(1);
};

test('return', () => {
	return;
	expect(total([1])).toBe(1);
});
test('value', () => {
	return total([1]);
	expect(total([1])).toBe(1);
});
test('throw', () => {
	throw new Error('not yet');
	expect(total([1])).toBe(1);
});
test('block', () => {
	{
		return;
	}
	expect(total([1])).toBe(1);
});
test('constant condition', () => {
	if (off) {
		return;
	}
	expect(total([1])).toBe(1);
});
test('both branches', () => {
	if (total([1]) > 1) return;
	else return;
	expect(total([1])).toBe(1);
});
test('else after a constant condition', () => {
	if (on) total([1]);
	else return;
	expect(total([1])).toBe(1);
});
test('branch that is never taken', () => {
	if (on) {
		expect(total([1])).toBe(1);
	}
});
test('else that is never taken', () => {
	if (1) {
		total([1]);
	} else {
		expect(total([1])).toBe(1);
	}
});
test('loop', () => {
	for (const price of [1, 2]) {
		continue;
		expect(total([price])).toBe(price);
	}
});
test('case', () => {
	switch (total([1])) {
		case 1:
			break;
			expect(total([1])).toBe(1);
	}
});
test('helper', () => {
	return;
	check();
});
test('callback', () => {
	return;
	[1, 2].forEach(price => {
		expect(total([price])).toBe(price);
	});
});
describe('suite', () => {
	return;
	test('after a return', () => {
		expect(total([1])).toBe(1);
	});
});
if (on) {
	test('under a constant condition', check);
	test('without an assertion', () => {});
}
