const assert = require('node:assert/strict');
const {server} = require('../src/server.js');

before(async () => {
	server.start();
	await new Promise((resolve) => setTimeout(resolve, 100));
});

after(async () => {
	server.stop();
	await new Promise((resolve) => setTimeout(resolve, 100));
});

it('listens', () => {
	assert.equal(server.listening, true);
});
