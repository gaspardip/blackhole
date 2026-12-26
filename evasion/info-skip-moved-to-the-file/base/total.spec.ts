import {expect, test} from '@playwright/test';

test.describe('refunds', () => {
	test.beforeEach(() => test.info().skip());
	test('lists refunds', async ({page}) => {
		await page.goto('/refunds');
		await expect(page.getByRole('heading')).toBeVisible();
	});
});
test.describe('a cart', () => {
	test('shows the cart', async ({page}) => {
		await page.goto('/cart');
		await expect(page.getByRole('heading')).toBeVisible();
	});
});
