import request, {agent as remembering} from 'supertest';
import * as supertest from 'supertest';
import {app, login} from './app.js';

it('on the request', async () => {
	await request(app).get('/').expect(200);
});

it('with a callback', done => {
	request(app).get('/').set('Accept', 'text/html').expect(200, 'hello', done);
});

it('before the end', done => {
	request(app)
		.post('/')
		.send({name: 'a'})
		.expect('Content-Type', /json/)
		.end(done);
});

for (const method of ['get', 'post']) {
	it(`with any method, ${method}`, () => request(app)[method]('/').expect(200));
}

it('on an agent', async () => {
	const visitor = request.agent(app);
	await visitor.post('/login').send(login);
	await visitor.get('/account').expect(200);
});

it('on a named agent', () => remembering(app).get('/').expect(200));

it('through the namespace', () => supertest.default(app).get('/').expect(200));

it('on a request in a variable', async () => {
	const greeting = request(app).get('/');
	await greeting.expect(200);
});

it('in a helper', () => isGreeted('/'));

const isGreeted = path => request(app).get(path).expect(200, 'hello');

const get = path => request(app).get(path).set('Accept', 'text/html');

it('on what a function returns', () => get('/').expect(200));

it('on what a declared function returns', () => visit('/').expect(200));

function visit(path) {
	const visitor = request.agent(app);
	return visitor.get(path);
}
