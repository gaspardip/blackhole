import {expect, test as base} from 'vitest';
import {server} from '../src/server.js';

const test = base.extend({port: 8080});

base.beforeAll(() => server.start());
test.beforeEach(({port}) => server.reset(port));
test.afterEach(() => server.flush());
test.afterAll(() => server.stop());

test('listens', ({port}) => {
	expect(server.port).toBe(port);
});
