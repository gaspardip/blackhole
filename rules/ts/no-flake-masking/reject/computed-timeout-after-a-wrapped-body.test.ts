import {expect, it} from 'vitest';
import {withServer} from './server.js';
import {total} from '../src/total.js';

const adds = withServer(async (server) => {
	expect(total(await server.prices())).toBe(6);
});
const patience = 10 * 1000;

it('adds prices from a server', adds, 10 * 1000);
it('adds prices from a slow server', adds, patience);
it('adds prices from a server on CI', adds, process.env.CI ? 20_000 : 5_000);
