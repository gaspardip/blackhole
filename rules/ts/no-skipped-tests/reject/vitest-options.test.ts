import {describe, expect, test} from 'vitest';
import {total} from '../src/total.js';

test('adds two prices', {fails: true}, () => {
	expect(total([1, 2])).toBe(4);
});

describe('three prices', {fails: true}, () => {
	test('adds', () => {
		expect(total([1, 2, 3])).toBe(7);
	});
});

test('adds four prices', {only: true}, () => {
	expect(total([1, 2, 3, 4])).toBe(10);
});
