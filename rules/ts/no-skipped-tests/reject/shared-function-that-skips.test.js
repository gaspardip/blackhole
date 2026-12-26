const off = function () {
	this.skip();
};
const waits = () => {
	pending();
};
const later = (name, run) => it.skip(name, run);
const table = (rows) => {
	rows.forEach((row) => it.skip(row, () => {}));
};
const suite = (name) => {
	describe(name, () => {
		it.skip('adds nothing', () => {});
	});
};

describe('hook 1', () => {
	before(off);
	beforeEach(waits);
});
describe('hook 2', () => {
	before(off);
	beforeEach(waits);
});
it('body 1', off);
it('body 2', off);
later('wrapped 1', () => {});
later('wrapped 2', () => {});
suite('cart 1');
suite('cart 2');
table(['row 1']);
table(['row 2']);
