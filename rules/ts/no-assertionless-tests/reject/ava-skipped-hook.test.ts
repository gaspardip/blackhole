import test from 'ava';
import {open} from './server.js';

test.beforeEach.skip(() => {
	open();
});

test('opens', () => {
	open();
});
