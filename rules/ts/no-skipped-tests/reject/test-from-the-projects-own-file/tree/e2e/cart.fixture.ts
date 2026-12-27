import {test as base, expect} from '@playwright/test';
import {CartPage} from './lib/cart-page';

export const test = base.extend<{cart: CartPage}>({
  cart: async ({page}, use) => {
    await use(new CartPage(page));
  },
});
export {expect};
