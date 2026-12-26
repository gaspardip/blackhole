import {expect, test} from '@playwright/test';

const open = async () => {
	test.setTimeout(300_000);
};
test('opens', async ({page}) => {
	await test.step('open', open);
	await expect(page).toHaveTitle('Orders');
});
test.beforeEach(open);
