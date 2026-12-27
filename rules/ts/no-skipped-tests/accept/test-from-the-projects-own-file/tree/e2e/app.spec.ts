import {expect, test} from './app.fixture';

test('adds a price', async ({page}) => {
  await expect(page.getByText('3')).toBeVisible();
});
