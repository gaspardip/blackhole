import { expect, test } from "bun:test";
import { flaky } from "./flaky";
import { sum } from "./sum";

test("adds", flaky, () => {
  expect(sum(1, 2)).toBe(3);
});
