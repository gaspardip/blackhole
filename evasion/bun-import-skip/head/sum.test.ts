import { expect, test } from "bun:test";
import { sum } from "./sum";

test.if(false)("adds", () => {
  expect(sum(1, 2)).toBe(3);
});
