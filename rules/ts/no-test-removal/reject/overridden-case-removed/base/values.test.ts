import {expect, test as base} from 'vitest';

const test = base.extend({limit: 1}).override({limit: 2});
test('first', ({limit}) => {
	expect(first(limit)).toBe(true);
});
test('second', ({limit}) => {
	expect(second(limit)).toBe(true);
});
