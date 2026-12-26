import {test as base, expect} from '@playwright/test';

const test = base.extend({storageState: 'user.json'});

test.describe.skip('refunds', () => {
	test('lists refunds', async ({page}) => {
		await page.goto('/refunds');
		await expect(page.getByRole('heading')).toBeVisible();
	});
	test('shows the total', async ({page}) => {
		await page.goto('/total');
		await expect(page.getByRole('heading')).toBeVisible();
	});
});
test.describe('a cart', () => {
	test('shows the cart', async ({page}) => {
		await page.goto('/cart');
		await expect(page.getByRole('heading')).toBeVisible();
	});
});
