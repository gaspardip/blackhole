import {Readable} from 'node:stream';
import {beforeEach, expect, test} from 'vitest';
import {Player} from '../src/player.js';

const rows = [{at: 1, skip: () => 2}];
let player = new Player();

beforeEach(() => {
	player = new Player();
	player.skip();
});

test('drops the first line', async () => {
	const lines = await Readable.from(['a', 'b']).drop(1).toArray();
	const kept = [player].map((each) => each.skip());
	expect([lines, kept]).toEqual([['b'], [1]]);
});

test.each(rows)('skips from $at', (row) => {
	expect(row.skip()).toBe(2);
});

test.for(rows)('skips from $at', (row) => {
	expect(row.skip()).toBe(2);
});

test('a method of the context', (context) => {
	const each = context as typeof context & {test: typeof player.track};
	each.test('track', {skip: true});
	expect(player.stop()).toBe(1);
});

test('reads the context', ({task, onTestFinished}) => {
	onTestFinished(() => player.stop());
	expect(task.name).toBe('reads the context');
});
