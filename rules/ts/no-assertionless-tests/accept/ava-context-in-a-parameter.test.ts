import test from 'ava';
import {open} from './page.js';

export const pageTest = (title: string, pages: string[], run) => {
	for (const page of pages) {
		test.serial(`${page} - ${title}`, async t => {
			t.timeout(1000);
			await run(t, await open(page));
		});
	}
};

export const homeTest = (title: string, run) => {
	pageTest(title, ['home'], run);
};

export type PageTest = typeof pageTest;

function listed(title, run) {
	test(title, async t => {
		await run(t);
	});
}

export {listed};

const byDefault = run => {
	test('exported by name as the default', async t => {
		await run(t);
	});
};

export default byDefault;

export const counted = (left: number, run) => {
	test(`${left} left`, async t => {
		await run(t);
	});
	if (left > 0) {
		counted(left - 1, run);
	}
};
