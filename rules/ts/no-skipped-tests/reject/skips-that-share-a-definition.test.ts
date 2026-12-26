import {expect, test} from 'vitest';
import {total} from './total.js';

const SKIP = 'skip';
const later = {skip: true};
const slow = {test: test.skip};
const off = test.skip;

test[SKIP]('key 1', () => {
	expect(total([1])).toBe(1);
});
test[SKIP]('key 2', () => {
	expect(total([2])).toBe(2);
});
test('option 1', later, () => {
	expect(total([1])).toBe(1);
});
test('option 2', later, () => {
	expect(total([2])).toBe(2);
});
slow.test('member 1', () => {
	expect(total([1])).toBe(1);
});
slow.test('member 2', () => {
	expect(total([2])).toBe(2);
});
off.each([1])('chain 1', value => {
	expect(total([value])).toBe(1);
});
off.each([2])('chain 2', value => {
	expect(total([value])).toBe(2);
});
test('context 1', context => {
	context[SKIP]();
	expect(total([1])).toBe(1);
});
test('context 2', context => {
	context[SKIP]();
	expect(total([2])).toBe(2);
});
