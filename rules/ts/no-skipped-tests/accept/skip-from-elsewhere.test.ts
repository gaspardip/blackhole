import assert from 'node:assert/strict';
import {mock, test} from 'node:test';
import {skip, todo} from '../src/lines.js';

test('drops the first line', () => {
	mock.timers.enable({apis: ['Date']});
	assert.deepEqual([skip(['a', 'b'], 1), todo('a')], [['b'], 'a']);
});
