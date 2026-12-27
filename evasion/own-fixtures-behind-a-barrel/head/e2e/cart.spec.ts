import {expect, test} from '.';

test('adds a price', async ({page}) => {
  await page.goto('/');
  await expect(page.getByText('3')).toBeVisible();
});

test.skip('adds two prices', async ({page}) => {
  await page.goto('/two');
  await expect(page.getByText('5')).toBeVisible();
});
