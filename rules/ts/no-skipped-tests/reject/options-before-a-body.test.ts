import {test} from 'node:test';
import {it} from 'vitest';
import {flaky} from './options.js';
import {withServer} from './server.js';
import {total} from '../src/total.js';

test('adds prices', flaky, new Proxy(() => total([1, 2]), {}));
it('adds prices from a server', withServer(total), 10 * 1000);
it('adds prices from a slow server', withServer(total), process.env.CI ? 20_000 : 5_000);
