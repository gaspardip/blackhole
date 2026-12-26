import {expect, test} from '@jest/globals';
import {save, state} from '../src/save.js';

test('saves', async () => {
	save();
	await new Promise((resolve) => setTimeout(resolve, 50));
	expect(state.saved).toBe(1);
});
