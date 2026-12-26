import request from 'supertest';
import {app, parser} from './app.js';

it('sends and checks nothing', async () => {
	await request(app).get('/').set('Accept', 'text/html');
});

it('expects a token of a parser', () => {
	parser('1 + 1').next().expect('number');
});

it('hands the request to something else', () => {
	parser(request(app).get('/')).expect('number');
});

it('asks a local stand-in', () => {
	const request = () => ({get: () => ({expect: () => undefined})});
	request(app).get('/').expect(200);
});

const answers = path => {
	request(app).get(path);
	return parser(path);
};

it('asks what a function returns beside a request', () => {
	answers('/').expect(200);
});

const again = path => again(path);

it('asks a function that only calls itself', () => {
	again('/').expect(200);
});

const ask = path => supertest(app).get(path);

it('asks a global of that name', () => {
	ask('/').expect(200);
});
