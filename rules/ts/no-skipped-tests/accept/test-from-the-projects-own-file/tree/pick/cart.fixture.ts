import {test as base} from '@playwright/test';
import {noop} from './noop';

export const test = process.env.COVERAGE ? noop : base;
export function it(title: string, run: () => void) {
  return base(title, run);
}
export let check = base;
if (process.env.COVERAGE) check = noop;
export * from '@playwright/test';
