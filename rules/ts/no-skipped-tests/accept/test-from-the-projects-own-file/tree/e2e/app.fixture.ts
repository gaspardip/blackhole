import {expect as base, test as start} from '@playwright/test';

export const test = start.extend({});
export const expect = base.configure({timeout: 10_000});
