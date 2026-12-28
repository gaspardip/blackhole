import {mergeTests} from '@playwright/test';
import {mergeTests as merge, test as admin} from '.';
import {test as cart} from './cart.fixture';

const test = mergeTests(admin, cart);
const both = merge(admin, cart);

test.skip('adds a price', async ({page}) => {
  await page.goto('/');
});

both.skip('adds two prices', async ({page}) => {
  await page.goto('/');
});

const kit = {combine: mergeTests};
const joined = kit.combine(admin, cart);

joined.skip('adds three prices', async ({page}) => {
  await page.goto('/');
});
