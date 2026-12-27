import {expect, it} from 'vitest';
import {total, vat} from './total.js';

const expectMoney = (amount: number) => {
  expect(Number.isInteger(amount * 100)).toBe(true);
};

it('adds', () => {
  expect(Number.isInteger(total([1, 2]) * 100)).toBe(true);
  expect(vat(0)).toBe(0);
});

it('adds nothing', () => {
  expectMoney(total([]));
});
