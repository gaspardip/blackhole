import {mergeExpects, mergeTests} from '@playwright/test';
import {expect as app, test as appTest} from './app.fixture';
import {test as dbTest} from './db.fixture';

export const test = mergeTests(appTest, dbTest);
export const expect = mergeExpects(app);
