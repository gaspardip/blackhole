import {expect, test} from 'vitest';

test.each`
	price
	${1}
`('keeps $price', {retry: 3}, ({price}) => {
	expect(keep(price)).toBe(price);
});
const rows = test.each([1]);
rows('keeps %i', {retry: 3}, (price) => {
	expect(keep(price)).toBe(price);
});
