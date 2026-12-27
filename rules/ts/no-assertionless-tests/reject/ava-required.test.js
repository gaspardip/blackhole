const test = require('ava');
const {total} = require('../src/total.js');

test('adds two prices', (t) => {
	total([1, 2]);
});

test.serial('adds three prices', (t) => {
	t.log(total([1, 2, 3]));
});

require('ava').default('adds four prices', (t) => {
	total([1, 2, 3, 4]);
});
