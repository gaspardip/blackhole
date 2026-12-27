const test = require('ava');
const {total} = require('../src/total.js');

test.before((t) => {
	t.context.prices = [1, 2];
});

test('adds two prices', (t) => {
	t.is(total(t.context.prices), 3);
});

test.serial('adds no price', (t) => {
	t.is(total([]), 0);
});
