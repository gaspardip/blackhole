import {describe, expect, it} from 'vitest';
import {total} from './total.js';

const shared = () => {
	it('adds two prices', () => {
		expect(total([1, 2])).toBe(3);
	});
};

describe('a cart', shared);
describe.skip('an old cart', shared);
