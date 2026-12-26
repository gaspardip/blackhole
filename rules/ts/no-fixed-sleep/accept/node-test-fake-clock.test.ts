import assert from 'node:assert/strict';
import {test} from 'node:test';
import {save, state} from '../src/save.js';

test('saves', async (t) => {
	t.mock.timers.enable({apis: ['setTimeout', 'setInterval']});
	save();
	await new Promise((r) => setImmediate(r));
	t.mock.timers.tick(50);
	await new Promise((r) => setImmediate(r));
	assert.equal(state.saved, 1);
});
