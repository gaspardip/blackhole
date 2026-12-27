import {afterEach, describe, expect, it} from 'vitest';
import {open, total} from './total.js';

const nothingOpen = () => {
  expect(open()).toEqual([]);
};

describe('adds', () => {
  afterEach(nothingOpen);
  it('two numbers', () => {
    expect(total([1, 2])).toBe(3);
  });
});

describe('adds nothing', () => {
  afterEach(nothingOpen);
  it('to an empty list', () => {
    expect(total([])).toBe(0);
  });
});
