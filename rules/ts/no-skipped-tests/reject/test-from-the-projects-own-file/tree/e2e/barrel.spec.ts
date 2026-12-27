import {expect, test} from '.';

test.fixme('adds a price', async ({page}) => {
  await expect(page.getByText('3')).toBeVisible();
});
