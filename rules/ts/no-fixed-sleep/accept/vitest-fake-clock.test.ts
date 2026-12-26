import {afterEach, expect, test, vi} from 'vitest';
import {save, state} from '../src/save.js';

afterEach(() => {
	vi.useRealTimers();
});

test('saves', async () => {
	vi.useFakeTimers();
	save();
	await vi.advanceTimersByTimeAsync(50);
	expect(state.saved).toBe(1);
});
