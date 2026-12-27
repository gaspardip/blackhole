import assert from "node:assert";
import { check, parse } from "./parser";

it("binds an assertion and calls it", () => {
  const same = assert.equal.bind(assert);
  same(parse("1"), 1);
});

it("hands a bound assertion on", () => {
  check(assert.equal.bind(assert), parse("1"), 1);
});

it("calls a matcher with its receiver", () => {
  expect(parse("1")).toBe.call(null, 1);
});

it("checks after a context", () => {
  expect(parse("1")).withContext("one").toBe(1);
});

it("checks with another expect", () => {
  expect.configure({ soft: true })(parse("1")).toBe(1);
});

it("checks an element", async () => {
  await expect.element(parse("1")).toBeVisible();
});

it("checks a text", () => {
  expect(parse("1").toString()).toBe("1");
});

it("compares with a chai method that shares its name with a description", () => {
  expect(parse("1")).closeTo(1, 0.1);
});

it("compares with it after a negation", () => {
  expect(parse("1")).not.closeTo(2, 0.1);
});
