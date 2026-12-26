test.if(linux)('if', () => {
	total();
});
test.concurrentIf(linux)('concurrentIf', () => {
	total();
});
test.serialIf(linux)('serialIf', () => {
	total();
});
test.failingIf(linux)('failingIf', () => {
	total();
});
test.todoIf(linux)('todoIf', () => {
	total();
});
