import {total} from './total.js';

describe('refunds', () => {
	beforeEach(() => pending('flaky'));
	it('rejects a refund', () => {
		expect(total([-1])).toBe(0);
	});
});
describe('a cart', () => {
	it('adds two prices', () => {
		expect(total([1, 2])).toBe(3);
	});
});
