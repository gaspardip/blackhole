import test from 'ava';
import {add} from './add.js';

test('adds', t => t.is(add(1, 2), 3));
