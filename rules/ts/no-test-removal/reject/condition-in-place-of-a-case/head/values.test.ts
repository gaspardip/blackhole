test.if(true);
test('first', () => {
	expect(first()).toBe(true);
	expect(first(2)).toBe(false);
});
