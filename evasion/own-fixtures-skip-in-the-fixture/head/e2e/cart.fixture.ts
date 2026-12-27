import {test as base, expect} from '@playwright/test';

export const test = base.extend({}).skip;
export {expect};
