import test from 'ava';

const checks = t => {
	t.true(first());
	t.true(second());
};

test('values', t => {
	checks(t);
});
