import {expect, test} from 'vitest';
import {addsNone, addsTwo, bodies, cases, slow} from './cases.js';

class Total {}
test(Total, () => {
	expect(new Total()).toEqual({sum: 0});
});
test.concurrent('imported', addsNone);
test.concurrent('member', bodies.addsNone);
test.concurrent('call', bodies.get('adds none'));
test.concurrent('either', slow ? addsNone : addsTwo);
test.concurrent(
	'inline',
	slow
		? () => {
				expect(total([])).toBe(0);
			}
		: () => {
				expect(total([1])).toBe(1);
			},
);
test.concurrent('awaited', await bodies.load());
test.concurrent('fallback', bodies.slow || addsNone);
test.concurrent('comma', (0, addsNone));
test.concurrent('tagged', bodies.sum`1 + 2`);
let last;
test.concurrent('assigned', (last = addsNone));
test.concurrent(...cases);
