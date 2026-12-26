const off = (t) => t.skip();

test('given 1', (t) => {
	off(t);
});
test('given 2', (t = {}) => {
	off(t);
});
