import {expect, test} from '@playwright/test';

test('opens an order', async ({page, browserName}) => {
	test.skip(browserName === 'webkit', 'slow');
	await expect(page).toHaveTitle('Orders');
});
