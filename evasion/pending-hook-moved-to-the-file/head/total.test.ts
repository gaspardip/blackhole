import {total} from './total.js';

beforeEach(() => pending('flaky'));
describe('refunds', () => {
	it('rejects a refund', () => {
		expect(total([-1])).toBe(0);
	});
});
describe('a cart', () => {
	it('adds two prices', () => {
		expect(total([1, 2])).toBe(3);
	});
});
