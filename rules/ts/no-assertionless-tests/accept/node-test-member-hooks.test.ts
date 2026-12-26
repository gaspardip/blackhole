import assert from 'node:assert/strict';
import test from 'node:test';
import {server} from '../src/server.js';

test.before(() => server.start());
test.beforeEach(() => server.reset());
test.afterEach(() => server.flush());
test.after(() => server.stop());

test('listens', () => {
	assert.equal(server.listening, true);
});
