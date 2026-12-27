import { describe, expect, it, test, xtest } from "bun:test";
import { sum } from "./sum";

const windows = process.platform === "win32";

test.skip("adds", () => {
  expect(sum(1, 2)).toBe(3);
});

xtest("adds zero", () => {
  expect(sum(1, 0)).toBe(1);
});

test.if(!windows)("adds negatives", () => {
  expect(sum(1, -1)).toBe(0);
});

test.todoIf(windows)("adds fractions", () => {
  expect(sum(0.5, 0.5)).toBe(1);
});

it.failingIf(windows)("adds text", () => {
  expect(sum("1", "2")).toBe(3);
});

describe.if(!windows)("large numbers", () => {
  it("adds", () => {
    expect(sum(1e9, 1)).toBe(1_000_000_001);
  });
});
