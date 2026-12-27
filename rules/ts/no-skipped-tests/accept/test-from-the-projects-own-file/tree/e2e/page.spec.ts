import {expect, test} from './page.fixture';

test('adds a price', async ({page}) => {
  await expect(page.getByText('3')).toBeVisible();
});

test.describe('the cart', () => {
  test('adds two prices', async ({page}) => {
    await expect(page.getByText('5')).toBeVisible();
  });
});
