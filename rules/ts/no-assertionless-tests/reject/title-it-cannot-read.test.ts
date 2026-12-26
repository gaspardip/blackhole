import {test} from 'vitest';
import {names} from './names.js';
import {total} from './total.js';

for (const name of names) {
	test(name, () => {
		console.log(total([1]));
	});
}
