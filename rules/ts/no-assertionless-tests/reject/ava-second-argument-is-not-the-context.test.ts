import test from 'ava';
import {open} from '../src/page.js';

const shows = test.macro(async (t, page) => {
	await page.is('visible');
	t.log(page.title);
});

test('shows the title', shows, open('/'));
