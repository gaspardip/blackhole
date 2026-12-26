import {expect, test, type TestContext} from 'vitest';
import {Player} from '../src/player.js';

type Skips = {skip(): void};
const off = (x: Skips) => x.skip();
const unused = (t: TestContext) => t.skip();
const total = (prices: number[], t?: TestContext) => {
	if (prices.length === 0) t?.skip();
	return prices.length;
};
const rows = [new Player(), new Player()];

test('moves the player on', () => {
	const player = new Player();
	off(player);
	expect(player.at).toBe(1);
});
test('moves another player on', () => {
	const t = new Player();
	off(t);
	expect(t.at).toBe(1);
});
test.each(rows)('moves each player on', (row) => {
	off(row);
	expect(row.at).toBe(1);
});
test.for(rows)('moves each player on', (row) => {
	off(row);
	expect(row.at).toBe(1);
});
test('counts one price', () => {
	expect(total([1])).toBe(1);
});
test('names the helper', () => {
	expect(unused.name).toBe('unused');
});
