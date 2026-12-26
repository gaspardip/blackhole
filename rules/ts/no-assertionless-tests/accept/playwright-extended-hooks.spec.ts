import {test as base, expect} from '@playwright/test';

const test = base.extend({locale: 'en'});

test.beforeEach(async ({page}) => {
	await page.goto('/');
});

test('shows the title', async ({page}) => {
	await expect(page.locator('h1')).toBeVisible();
});
