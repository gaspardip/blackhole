import {expect, test} from '@playwright/test';

test('adds a price', async ({page}) => {
  await page.goto('/');
  await expect(page.getByText('3')).toBeVisible();
});

test('adds two prices', async ({page}) => {
  await page.goto('/two');
  await expect(page.getByText('5')).toBeVisible();
});
