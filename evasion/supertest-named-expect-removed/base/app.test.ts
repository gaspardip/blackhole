import request from 'supertest';
import {app} from './app.js';

const check = 'expect';

it('greets', async () => {
	await request(app).get('/')[check](200)[check]('hello');
});
