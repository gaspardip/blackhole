import test from 'ava';
import {open} from './server.js';

let server = open();

test.beforeEach(() => {
	server = open();
});

test.serial.before(() => {
	server = open();
});

test.afterEach.always(async () => {
	await server.close();
});

test('serves', async t => {
	t.is(await server.get('/'), 'ok');
});
