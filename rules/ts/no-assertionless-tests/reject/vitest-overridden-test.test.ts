import {expect, test as base} from 'vitest';

const test = base.extend({limit: 1}).override({limit: 2});
test('asserts', ({limit}) => {
	expect(total(limit)).toBe(3);
});
test('does not', ({limit}) => {
	total(limit);
});
