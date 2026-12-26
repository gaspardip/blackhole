import {test} from 'node:test';
import {expect, test as browserTest} from '@playwright/test';

test('adds none', {skip: true});
browserTest('opens', async ({page, browserName}) => {
	browserTest.skip(browserName === 'webkit', 'slow');
	await expect(page).toHaveTitle('Orders');
});
