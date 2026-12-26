import {beforeEach, test} from 'node:test';
import {queue} from '../src/queue.js';

type Run = () => void;
const later = (name: string, run: Run) => test(name, {skip: true}, run);
const either = (name: string, todo: boolean, run: Run) => test(name, {todo, skip: true}, run);
const pause = () => {
	test('paused', {skip: true}, () => {});
};

later('known option 1', () => {});
later('known option 2', () => {});
either('beside an unknown one 1', false, () => {});
either('beside an unknown one 2', false, () => {});
beforeEach(pause);
queue.before(pause);
