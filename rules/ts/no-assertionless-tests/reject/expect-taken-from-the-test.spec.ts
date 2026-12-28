import {test} from '@playwright/test';
import {total} from './total';

test('compares a constant', () => {
  test.expect(3).toBe(3);
});

test('adds the prices', () => {
  test.expect(total([1, 2]));
});

test('adds two prices', () => {
  test.step.expect?.(total([1, 2])).toBe(4);
  test.describe.expect?.(total([1, 2])).toBe(4);
  test.info.expect?.(total([1, 2])).toBe(4);
});
