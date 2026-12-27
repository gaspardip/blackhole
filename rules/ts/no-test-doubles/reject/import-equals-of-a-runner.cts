import vitest = require('vitest');

globalThis.fetch = async () => new Response('3');
export const expectTotal = (total: number) => {
	vitest.expect(total).toBe(3);
};
