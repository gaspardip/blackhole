const test = require('ava').default;
const {total} = require('./total.js');

test('adds two prices', t => {
	t.is(total([1, 2]), 3);
});
