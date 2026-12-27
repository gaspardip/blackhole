import check from './admin.fixture';
import {admin} from './default.fixture';

check.skip('adds a price', async ({page}) => {
  await page.goto('/');
});

admin.skip('opens the admin page', async ({page}) => {
  await page.goto('/admin');
});
