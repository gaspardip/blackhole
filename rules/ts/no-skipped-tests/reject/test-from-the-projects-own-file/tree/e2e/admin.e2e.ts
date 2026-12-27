import {test} from './admin.fixture';

test.skip('opens the admin page', async ({page}) => {
  await page.goto('/admin');
});
