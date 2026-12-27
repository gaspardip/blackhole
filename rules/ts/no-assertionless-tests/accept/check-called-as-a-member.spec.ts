import {test} from '@playwright/test';
import {CartPage} from './cart-page';
import * as steps from './steps';

const {api} = require('./api');

test('shows an empty cart', async ({page}) => {
  const cart = new CartPage(page);
  await cart.expectEmpty();
});

test('adds the prices', async ({page}) => {
  await new CartPage(page).assertTotal(3);
});

test('stores the order', async ({request}) => {
  await steps.assert_stored(request, 1);
});

test('sends the mail', async () => {
  await api.mail['assertSent']('order 1');
});

test('keeps the cart', async ({cart}) => {
  await cart.add('apple').assertTotal(1);
});
