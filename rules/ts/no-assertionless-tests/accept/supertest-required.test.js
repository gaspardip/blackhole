const request = require('supertest');
const {app} = require('./app.js');

const api = request(app);

it('through require', () => api.get('/').expect(200));

it('required in place', () => require('supertest')(app).get('/').expect(200));
