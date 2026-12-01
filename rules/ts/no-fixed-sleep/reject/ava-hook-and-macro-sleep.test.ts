import {setTimeout as delay} from 'node:timers/promises';
import test from 'ava';

test.beforeEach(async () => {
	await delay(100);
});

const waits = test.macro({
	async exec(t) {
		await delay(100);
		t.pass();
	},
});

test('waits', waits);
