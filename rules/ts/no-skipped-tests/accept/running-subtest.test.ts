import {test} from 'node:test';
import {sum} from './sum';
import {player} from './player';

test('subtests', async (t) => {
	await t.test('options', {skip: false, timeout: 9}, (s) => {
		s.assert.equal(sum(1, 1), 2);
	});
	await t.test('no options', (s) => {
		s.assert.equal(sum(1, 1), 2);
	});
	for (const [title, total] of [['two', 2], ['three', 3]] as const) {
		await t.test(title, (s) => {
			s.assert.equal(sum(1, total - 1), total);
		});
	}
	t.assert.equal(sum(1, 2), 3);
});
test('no context', (t) => {
	player.test('track', {skip: true}, () => {});
	t.assert.equal(sum(1, 2), 3);
});
