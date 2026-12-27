const {check} = require('./fixtures.js');
const {cartTest} = require('./fixtures');

check.skip('adds', () => {
  expect(1 + 1).toBe(2);
});

cartTest.skip('is empty', ({cart}) => {
  expect(cart).toEqual([]);
});
