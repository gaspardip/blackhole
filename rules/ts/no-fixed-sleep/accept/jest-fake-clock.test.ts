import {afterEach, expect, jest, test} from '@jest/globals';
import {save, state} from '../src/save.js';

afterEach(() => {
	jest.useRealTimers();
});

test('saves', async () => {
	jest.useFakeTimers();
	save();
	await jest.advanceTimersByTimeAsync(50);
	expect(state.saved).toBe(1);
});
