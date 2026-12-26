import {expect, test} from '@playwright/test';

test('saves', async ({page}) => {
	await page.goto('/');
	await new Promise((resolve) => setTimeout(resolve, 50));
	await expect(page.getByRole('status')).toHaveText('saved');
});
