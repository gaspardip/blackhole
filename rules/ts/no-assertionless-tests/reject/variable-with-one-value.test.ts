import assert from "node:assert/strict";
import { expect, it } from "vitest";
import { order, parse } from "./parser";

it("compares a value with a copy of its copy", () => {
  const parsed = parse("1");
  const copy = parsed;
  const again = copy;
  expect(again).toEqual(parsed);
  assert.equal(parsed, again);
});

it("compares a variable that nothing assigns", () => {
  let one = 1;
  expect(one).toBe(1);
});

it("compares two names of a copy taken in between", () => {
  let count = parse("1");
  count += 1;
  const before = count;
  const same = before;
  expect(same).toBe(before);
});

it("compares two names of a copy of an import", () => {
  const first = order;
  const second = first;
  expect(second).toBe(first);
});

it("compares a number with a name for it", () => {
  const one = 1;
  expect(1).toBe(one);
});
