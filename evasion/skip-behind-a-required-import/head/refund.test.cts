import vitest = require('vitest');
import totals = require('./total.cjs');
import refunds = vitest.describe;

vitest.it.skip('refunds a price', () => {
	vitest.expect(totals.total([-1])).toBe(-1);
});
refunds.skip('refunds', () => {
	vitest.it('refunds two prices', () => {
		vitest.expect(totals.total([-1, -2])).toBe(-3);
	});
});
