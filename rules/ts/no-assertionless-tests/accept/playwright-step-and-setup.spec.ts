import {expect, test} from '@playwright/test';

test.describe('signed in', () => {
	test.use({locale: 'es-AR'});
	test.beforeEach(async ({page}) => {
		await page.goto('/');
	});
});

test('opens an order', async ({page}) => {
	await test.step('open the list', async () => {
		await page.goto('/orders');
	});
	await expect(page).toHaveTitle('Orders');
});
