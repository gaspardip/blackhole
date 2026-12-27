const test = require('ava');
const {total} = require('../src/total.js');

test('adds two prices', (t) => {
	t.is(total([1, 2]), 3);
});
