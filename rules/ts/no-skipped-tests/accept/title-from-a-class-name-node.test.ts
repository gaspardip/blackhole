import assert from 'node:assert/strict';
import {describe, it} from 'node:test';
import {adds} from './adds.js';
import {Basket} from '../src/basket.js';

describe(Basket.name, () => {
	it(Basket.prototype.total.name, () => {
		assert.equal(new Basket([1, 2]).total(), 3);
	});
	it(Basket.prototype.add.name, adds);
});
