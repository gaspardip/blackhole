import test from 'ava';
import {imported, names, slow} from './names.js';
import {total} from './total.js';

test(slow ? 'slow' : 'quick', t => {
	t.is(total([1]), 1);
});
for (const {name, values, sum} of names) {
	test(name, t => {
		t.is(total(values), sum);
	});
}
test(imported.title, t => {
	t.is(total([1]), 1);
});
test('imported', imported, () => 1);
test(imported, 1);
