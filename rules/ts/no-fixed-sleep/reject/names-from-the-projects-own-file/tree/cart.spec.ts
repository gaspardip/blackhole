import {expect} from '@playwright/test';
import {sleep, test, timers} from './fixtures';

test('adds a price', async ({page}) => {
  await sleep(500);
  await expect(page.getByText('3')).toBeVisible();
});

test('adds two prices', async ({page}) => {
  await new Promise(resolve => setTimeout(resolve, 500));
  await expect(page.getByText('5')).toBeVisible();
});

test('adds three prices', async ({page}) => {
  await timers.setTimeout(500);
  await expect(page.getByText('9')).toBeVisible();
});
