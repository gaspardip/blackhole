import {beforeEach, test} from 'vitest';

let bail: () => void;
test('above 1', () => {
	bail();
});
test('above 2', () => {
	bail();
});
beforeEach((t) => {
	bail = () => t.skip();
	if (process.platform === 'win32') bail();
});
test('below', () => {
	bail();
});
