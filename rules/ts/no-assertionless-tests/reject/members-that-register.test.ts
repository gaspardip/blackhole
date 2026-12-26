import {it as nodeIt, test as nodeTest} from 'node:test';
import {test} from 'vitest';

nodeTest.it('member', () => {
	total();
});
nodeIt.expectFailure('modifier', () => {
	total();
});
test.concurrent('concurrent', () => {
	total();
});
test.sequential('sequential', () => {
	total();
});
test.each([1])('each', () => {
	total();
});
test.for`
	price
	${1}
`('for', () => {
	total();
});
test.scoped({price: 1})('scoped', () => {
	total();
});
