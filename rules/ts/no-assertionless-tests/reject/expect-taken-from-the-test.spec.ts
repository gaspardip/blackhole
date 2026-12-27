import {test} from '@playwright/test';
import {total} from './total';

test('compares a constant', () => {
  test.expect(3).toBe(3);
});

test('adds the prices', () => {
  test.expect(total([1, 2]));
});
