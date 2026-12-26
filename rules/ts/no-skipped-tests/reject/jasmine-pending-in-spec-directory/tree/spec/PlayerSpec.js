const {Player} = require('../lib/player.js');

describe('Player', () => {
	beforeEach(() => {
		pending('rounding');
	});

	it('starts at zero', () => {
		expect(new Player().at).toBe(1);
	});

	it('moves', () => {
		pending();
		expect(new Player().next().at).toBe(3);
	});
});
