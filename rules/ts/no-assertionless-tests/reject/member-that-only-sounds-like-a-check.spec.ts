import {test} from '@playwright/test';
import {expect} from './expect';
import {cart} from './cart';

test('plans a check', () => {
  expect.assertions(1);
});

test('reads what it expects', () => {
  cart.expectedTotal();
});

test('names a check without calling it', () => {
  cart.assertTotal;
});
