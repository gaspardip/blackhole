const test = require('ava').default;
const {total} = require('./total.js');

const adds = test.macro((t, prices, expected) => {
	t.is(total(prices), expected);
});

test('adds two prices', adds, [1, 2], 3);
