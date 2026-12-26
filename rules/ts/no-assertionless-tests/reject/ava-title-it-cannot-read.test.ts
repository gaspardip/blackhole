import test from 'ava';
import {imported, names, slow} from './names.js';
import {total} from './total.js';

test(slow ? 'slow' : 'quick', t => {
	t.log(total([1]));
});
for (const name of ['one', 'two']) {
	test(name, t => {
		t.log(total([1]));
	});
}
names.forEach(({name}) => {
	test.serial(name, t => {
		t.log(total([1]));
	});
});
const adds = title => {
	test(title, t => {
		t.log(total([1]));
	});
};
adds('adds');
test(imported.title, t => {
	t.log(total([1]));
});
test(imported, () => 1);
