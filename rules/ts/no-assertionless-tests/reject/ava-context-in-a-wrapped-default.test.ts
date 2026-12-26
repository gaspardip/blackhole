import test from 'ava';
import {visit} from './page.js';

const start = register => {
	register(visit);
	return register;
};

export default start(function pageTest(run) {
	test('handed to a function here', async t => {
		await run(t);
	});
});
