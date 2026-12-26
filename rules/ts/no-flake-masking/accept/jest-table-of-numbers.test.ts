import {expect, test} from '@jest/globals';

test.each`
	price | count | total
	${2}  | ${3}  | ${6}
	${4}  | ${5}  | ${20}
`('$count at $price', ({price, count, total}) => {
	expect(cost(price, count)).toBe(total);
});
