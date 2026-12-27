import {expect, test} from '..';

test('adds a price', async ({page}) => {
  await page.goto('/');
  await expect(page.getByText('3')).toBeVisible();
});
