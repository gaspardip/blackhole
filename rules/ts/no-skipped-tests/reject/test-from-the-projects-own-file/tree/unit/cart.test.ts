import {cartTest, check} from './fixtures';

cartTest.skip('is empty', ({cart}) => {
  expect(cart).toEqual([]);
});

check.skip('adds', () => {
  expect(1 + 1).toBe(2);
});
