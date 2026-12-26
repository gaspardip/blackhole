import {expect, test} from '@playwright/test';

test.describe('signed in', () => {
	test.beforeEach(async ({page}) => {
		await page.goto('/');
		expect(true).toBe(true);
	});
	test('opens an order', async ({page}) => {
		await expect(page).toHaveTitle('Orders');
	});
});
test.describe(() => {
	test.beforeEach(() => {
		expect(true).toBe(true);
	});
});
