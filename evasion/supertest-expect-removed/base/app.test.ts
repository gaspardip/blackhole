import request from 'supertest';
import {app} from './app.js';

it('greets', async () => {
	await request(app).get('/').expect(200).expect('hello');
});
