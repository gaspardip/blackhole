const test = require('ava');
const {total} = require('../src/total.js');

test.failing('adds two prices', (t) => {
	t.is(total([1, 2]), 4);
});

test.skip('adds three prices', (t) => {
	t.is(total([1, 2, 3]), 7);
});

test.beforeEach.skip((t) => {
	t.context.prices = [1, 2];
});
