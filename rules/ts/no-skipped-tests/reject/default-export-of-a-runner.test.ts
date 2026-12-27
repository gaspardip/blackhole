import bun from "bun:test";
import * as mocha from "mocha";
import { sum } from "./sum";

bun.test.skip("adds", () => {
  bun.expect(sum(1, 2)).toBe(3);
});

mocha.default.it.skip("adds zero", () => {
  bun.expect(sum(1, 0)).toBe(1);
});
