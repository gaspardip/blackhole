const assert = require('node:assert/strict');
const {server} = require('../src/server.js');

suiteSetup(async () => {
	server.start();
	await new Promise((resolve) => setTimeout(resolve, 100));
});

setup(async () => {
	await new Promise((resolve) => setTimeout(resolve, 100));
});

teardown(async () => {
	await new Promise((resolve) => setTimeout(resolve, 100));
});

suiteTeardown(async () => {
	server.stop();
	await new Promise((resolve) => setTimeout(resolve, 100));
});

test('listens', () => {
	assert.equal(server.listening, true);
});
