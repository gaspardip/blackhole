import {expect, it} from 'vitest';
import {withServer} from './server.js';
import {total} from '../src/total.js';

it('adds prices from a server', withServer(async (server) => {
	expect(total(await server.prices())).toBe(6);
}), 500);
