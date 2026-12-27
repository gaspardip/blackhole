import assert from 'node:assert/strict';
import {describe, test} from 'node:test';
import {body, flaky, options, withApp} from './options.js';
import {total} from '../src/total.js';

const adds = () => {
	assert.equal(total([1, 2]), 3);
};
test(flaky, adds);
test(options.flaky, adds);
test(flaky, withApp(adds));
test(adds, flaky);
test('adds', flaky, withApp(adds));
test('adds', flaky, body);
test('adds', flaky, ...body);
test('adds', ...flaky, adds);
describe('sums', flaky, withApp(() => {
	test('adds', adds);
}));
