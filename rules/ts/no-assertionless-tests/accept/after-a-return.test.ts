import {beforeAll, expect, test} from 'vitest';
import {total} from './total.js';

const state = {ready: false};
let down;
beforeAll(() => {
	state.ready = true;
	try {
		total([1]);
	} catch {
		down = true;
	}
});

test('returned assertion', () => {
	return expect(total([1])).toBe(1);
});
test('condition it cannot read', () => {
	if (total([1]) > 1) {
		return;
	}
	expect(total([1])).toBe(1);
});
test('variable that a hook may write', () => {
	if (down) return;
	expect(total([1])).toBe(1);
});
test('variable read before its declaration', () => {
	if (late) return;
	expect(total([1])).toBe(1);
	var late = true;
});
test('field that changes', () => {
	if (state.ready) {
		expect(total([1])).toBe(1);
	}
});
test('hoisted function', () => {
	check();
	return;
	function check() {
		expect(total([1])).toBe(1);
	}
});
test('nested function', () => {
	const price = () => {
		return 1;
	};
	expect(total([price()])).toBe(1);
});
test('loop', () => {
	for (const price of [1, 2]) {
		if (price === total([1])) break;
	}
	expect(total([1])).toBe(1);
});
test('labelled block', () => {
	prices: {
		break prices;
	}
	expect(total([1])).toBe(1);
});
test('case', () => {
	switch (total([1])) {
		case 2:
			return;
		default:
			expect(total([1])).toBe(1);
	}
});
test('finally', () => {
	try {
		return;
	} finally {
		expect(total([1])).toBe(1);
	}
});

export const check = (quiet = true) => {
	if (quiet) return;
	expect(total([1])).toBe(1);
};
test('default of an exported function', () => {
	check(false);
});
