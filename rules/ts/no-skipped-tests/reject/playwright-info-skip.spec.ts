import {test as base, expect} from '@playwright/test';

const test = base.extend({locale: 'en'});

base.beforeEach(async ({page}, testInfo) => {
	testInfo.skip();
	await page.goto('/');
});

test.beforeEach(async ({page}, testInfo) => {
	testInfo.fixme();
	await page.goto('/');
});

test.afterEach(async ({page}, testInfo) => {
	testInfo.fail();
	await page.close();
});

test('shows the total', async ({page}, info) => {
	info.fail(true, 'rounding');
	await expect(page.getByRole('status')).toHaveText('4');
});

test('shows the tax', async ({page}, {fixme}) => {
	fixme();
	await expect(page.getByRole('status')).toHaveText('5');
});
