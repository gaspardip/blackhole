import {test} from '@playwright/test';
import {total} from './total';

const {expect} = test;
const cart = test.extend({});

test('adds the prices', () => {
  expect(total([1, 2])).toBe(3);
});

cart('adds nothing', () => {
  cart.expect.soft(total([])).toBe(0);
});
