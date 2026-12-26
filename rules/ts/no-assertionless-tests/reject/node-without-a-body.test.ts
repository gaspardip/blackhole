import assert from 'node:assert/strict';
import test from 'node:test';

const addsNone = () => {
	assert.equal(total([]), 0);
};
test();
test('adds ' + 'none');
test(String('call'));
test('options', {timeout: 500});
test({name: 'null', fn: null});
test('undefined', {fn: undefined});
test({name: 'empty', fn: () => {}});
test('replaced', {fn: undefined}, addsNone);
test('replaced by an empty one', {fn() {}}, addsNone);
