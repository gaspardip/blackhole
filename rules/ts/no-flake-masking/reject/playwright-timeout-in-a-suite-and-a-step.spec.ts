import {expect, test} from '@playwright/test';

test.describe('orders', () => {
	test.setTimeout(300_000);
	test('opens', async ({page}) => {
		await test.step('load', async () => {
			test.setTimeout(300_000);
			await page.goto('/orders');
		});
		await expect(page).toHaveTitle('Orders');
	});
});
