import {test, expect} from '@playwright/test';
test.beforeEach(async ({page}) => {
	await page.goto('/');
});
test('shows', async ({page}) => {
	await expect(page.locator('h1')).toBeVisible();
});
