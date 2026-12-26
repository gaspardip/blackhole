import {test} from 'vitest';

test('title only');
test('undefined', undefined);
test('null', null);
test('void', void 0);
test('options', {timeout: 500});
test(() => {
	expect(total([])).toBe(0);
});
test(function addsNone() {
	expect(total([])).toBe(0);
}, undefined);
test('empty spread', ...[]);
test('either', slow ? undefined : null);
test.concurrent('number', -1);
test.each([1])('table');
test.extend({limit: 1})('extended', NaN);
var cyclic = cyclic || undefined;
test.concurrent('cyclic', cyclic);
test.concurrent('infinity', Infinity);
test.concurrent('fn is no option here', {
	fn() {
		expect(total([])).toBe(0);
	},
});
test('fourth argument', {}, undefined, () => {
	expect(total([])).toBe(0);
});
