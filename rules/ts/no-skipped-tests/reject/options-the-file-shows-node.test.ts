import assert from 'node:assert/strict';
import {describe, test} from 'node:test';
import {slow} from './app.js';
import {total} from '../src/total.js';

const adds = () => {
	assert.equal(total([1, 2]), 3);
};
const off = (name) => ({name, skip: true});
test(off('adds'), adds);
describe(off('sums'), () => {
	test('adds', adds);
});
for (const options of [{name: 'adds', todo: true}, {name: 'adds again'}]) {
	test(options, adds);
}
const register = (options) => test(options, adds);
register({name: 'adds', skip: slow});
test('adds', slow ? {skip: true} : adds);
