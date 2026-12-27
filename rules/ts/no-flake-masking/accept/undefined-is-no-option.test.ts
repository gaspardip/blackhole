import { test } from "bun:test";
import { expect, it } from "vitest";
import { sum } from "./sum";

it("adds", undefined, () => {
  expect(sum(1, 2)).toBe(3);
});

it("adds again", () => {
  expect(sum(2, 2)).toBe(4);
}, undefined);

test("adds in Bun", undefined, () => {
  expect(sum(1, 3)).toBe(4);
});
