import {expect, test} from './cart.fixture';

test.skip('adds a price', async ({page}) => {
  await expect(page.getByText('3')).toBeVisible();
});
