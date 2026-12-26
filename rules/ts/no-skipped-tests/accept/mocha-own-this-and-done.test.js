const assert = require('node:assert/strict');
const {load} = require('../src/load.js');

let player;

beforeEach(function (done) {
	this.timeout(500);
	player = {
		at: 0,
		skip() {
			this.at += 1;
		},
		next() {
			this.skip();
		},
	};
	load(player, done);
});

it('moves on', function () {
	class Queue {
		skip() {
			this.at = player.at;
		}

		next() {
			this.skip();
			return this;
		}
	}
	player.next();
	assert.equal(new Queue().next().at, 1);
});
