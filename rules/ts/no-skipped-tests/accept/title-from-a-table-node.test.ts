import assert from 'node:assert/strict';
import {test} from 'node:test';
import {cases} from './cases.js';
import {total} from '../src/total.js';

for (const row of cases) {
	test(row.title, () => {
		assert.equal(total(row.prices), row.sum);
	});
}
const adds = (title, prices, sum) => test(title, () => assert.equal(total(prices), sum));
adds('two prices', [1, 2], 3);
