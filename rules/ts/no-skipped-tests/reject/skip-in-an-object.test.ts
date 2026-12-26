import {beforeEach, test} from 'vitest';
import {ready} from './ready.js';

const bodies = {
	adds: ({skip}) => {
		skip();
	},
	waits: context => {
		if (!ready()) context.skip();
	},
};
const named = bodies.adds;

test('named', named);
beforeEach(bodies.waits);
