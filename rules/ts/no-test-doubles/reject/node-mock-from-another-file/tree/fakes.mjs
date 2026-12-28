import runner, { mock } from "node:test";

export { mock as swap } from "node:test";
export const fakes = mock;
export const own = runner.mock;
