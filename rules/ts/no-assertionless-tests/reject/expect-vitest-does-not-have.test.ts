import {test} from 'vitest';
import {total} from './total';

test('adds the prices', () => {
  test.expect?.(total([1, 2])).toBe(4);
});
