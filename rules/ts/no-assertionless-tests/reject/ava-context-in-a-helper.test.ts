import test from 'ava';
import {createServer} from './server.js';
import {parse} from './parse.js';

const logs = (t, value) => {
	t.log(value);
};

test('helper without an assertion', t => {
	logs(t, parse('1'));
});

test('imported helper', async t => {
	const server = await createServer(t);
	await server.get('/');
});

const isOne = t => {
	t.is(1, 1);
};

test('constant in a helper', t => {
	isOne(t);
});

const passes = t => {
	t.pass();
};

test('only a pass in a helper', t => {
	t.plan(1);
	passes(t);
});

const second = (t, page) => {
	page.is('visible');
};

test('context in another position', t => {
	second(t, parse('1'));
});

const opens = t => {
	t.truthy(parse('1'));
};

test.beforeEach(t => {
	opens(t);
});

test('helper that only a hook hands its context', () => {
	opens(createServer());
});
