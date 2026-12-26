import assert from 'node:assert/strict';
import {test} from 'node:test';
import {parse} from '../src/parse.js';

test('rejects an empty price', () => {
	try {
		parse('');
	} catch (error) {
		assert.match(String(error), /empty/);
		return;
	}
	assert.fail('parse accepted an empty price');
});
