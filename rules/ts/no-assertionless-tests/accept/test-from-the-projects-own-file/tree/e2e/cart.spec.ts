import {expect, test} from './cart.fixture';

test('adds the prices', async ({cart}) => {
  await cart.add('apple');
  expect(await cart.total()).toBe(3);
});

test('shows an empty cart', async ({cart}) => {
  await test.expect(cart.rows).toHaveCount(0);
});
