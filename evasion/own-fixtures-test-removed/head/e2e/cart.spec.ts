import {expect, test} from './cart.fixture';

test('adds a price', async ({page}) => {
  await page.goto('/');
  await expect(page.getByText('3')).toBeVisible();
});
