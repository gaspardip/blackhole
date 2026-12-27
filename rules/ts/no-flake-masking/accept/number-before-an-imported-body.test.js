import { expect, test } from "@jest/globals";
import { it } from "mocha";
import { sum } from "./sum";

test("adds", 1, () => {
  expect(sum(1, 2)).toBe(3);
});

it("adds nothing", 1, () => {
  expect(sum(1, 0)).toBe(1);
});
