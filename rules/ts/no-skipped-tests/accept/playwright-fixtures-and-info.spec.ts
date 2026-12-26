import {test as base, expect} from '@playwright/test';
import {Player} from '../src/player.js';

const test = base.extend<{player: Player; skip: () => Promise<void>}>({
	player: async ({page}, use) => {
		await use(new Player(page));
	},
	skip: async ({page}, use) => {
		await use(() => page.getByRole('button', {name: 'Skip'}).click());
	},
});

test.beforeEach(async ({player}, testInfo) => {
	testInfo.setTimeout(testInfo.timeout + 1000);
	await player.skip();
});

test('skips the intro', async ({player}, testInfo) => {
	await player.skip();
	await testInfo.attach('at', {body: String(player.at)});
	await expect(player.status).toHaveText('1');
});

test('skips from the button', async ({player, skip}) => {
	await skip();
	await expect(player.status).toHaveText('1');
});
