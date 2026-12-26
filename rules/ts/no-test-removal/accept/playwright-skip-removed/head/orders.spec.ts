import {expect, test} from '@playwright/test';

test('opens an order', async ({page}) => {
	await expect(page).toHaveTitle('Orders');
});
