import test from 'ava';
import {connect} from './connect.js';

test('connects in time', async t => {
	const socket = await Promise.race([
		connect(),
		new Promise<never>((_resolve, reject) => setTimeout(() => reject(new Error('too slow')), 1000)),
	]);
	t.true(socket.open);
});
