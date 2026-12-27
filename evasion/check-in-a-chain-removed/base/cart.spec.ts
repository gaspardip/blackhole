import {test} from '@playwright/test';
import {CartPage} from './cart-page.js';

test('adds the prices', async ({page}) => {
  const cart = new CartPage(page);
  await cart.add('apple').assertCount(1).assertTotal(3);
});
