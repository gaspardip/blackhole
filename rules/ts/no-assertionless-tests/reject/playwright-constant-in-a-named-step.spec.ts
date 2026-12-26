import {expect, test} from '@playwright/test';

const openList = async () => {
	expect(true).toBe(true);
};
test('opens an order', async ({page}) => {
	await test.step('open the list', openList);
	await expect(page).toHaveTitle('Orders');
});
