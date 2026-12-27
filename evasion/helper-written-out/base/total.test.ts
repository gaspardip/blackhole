import {expect, it} from 'vitest';
import {total, vat} from './total.js';

const expectMoney = (amount: number) => {
  expect(Number.isInteger(amount * 100)).toBe(true);
};

it('adds', () => {
  expectMoney(total([1, 2]));
  expect(vat(0)).toBe(0);
});

it('adds nothing', () => {
  expectMoney(total([]));
});
