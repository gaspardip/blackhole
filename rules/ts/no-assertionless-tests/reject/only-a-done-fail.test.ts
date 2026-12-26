import {test} from '@jest/globals';
import {connect} from './server.js';

test('connects', done => {
	const server = connect();
	server.on('error', () => done.fail('refused'));
	server.on('open', done);
});
