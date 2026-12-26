import {expect, test} from '@playwright/test';
import type {Player} from '../src/player.js';

const off = (player: Player) => player.skip();
const watch = test.extend<{player: Player}>({
	player: async ({page}, use) => {
		await use(await page.evaluateHandle('player').then((handle) => handle.jsonValue() as Promise<Player>));
	},
});

watch('moves on', async ({player}) => {
	off(player);
	expect(player.at).toBe(1);
});
