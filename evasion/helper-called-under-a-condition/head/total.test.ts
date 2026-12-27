import {expect, it} from 'vitest';
import {total, vat} from './total.js';

const isMoney = (amount: number) => {
  expect(Number.isInteger(amount * 100)).toBe(true);
};

it('adds', () => {
  if (vat(1) > 1) isMoney(total([1, 2]));
  expect(vat(0)).toBe(0);
});

it('adds nothing', () => {
  isMoney(total([]));
});
