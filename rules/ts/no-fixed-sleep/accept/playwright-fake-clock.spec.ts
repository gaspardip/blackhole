import {expect, test} from '@playwright/test';

test('saves', async ({page}) => {
	await page.clock.install();
	await page.goto('/');
	await page.clock.runFor(50);
	await expect(page.getByRole('status')).toHaveText('saved');
});
