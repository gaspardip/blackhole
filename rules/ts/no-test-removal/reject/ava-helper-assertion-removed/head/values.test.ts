import test from 'ava';

const checks = t => {
	t.true(first());
};

test('values', t => {
	checks(t);
});
