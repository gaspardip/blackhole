import {test as base} from '@playwright/test';
import {CartPage} from './cart-page';

export const test = base.extend({
  cart: async ({page}, use) => use(new CartPage(page)),
});
export const expect = test.expect;
