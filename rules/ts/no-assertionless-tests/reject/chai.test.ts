import { assert, expect } from "chai";
import { expect as vitest } from "vitest";
import { expect as own } from "./expect";
import { parse } from "./parser";

it("asserts nothing", () => {
  parse("1");
});

it("never calls the method", () => {
  expect(parse("1")).to.equal;
});

it("stops at a filler", () => {
  expect(parse("1")).to.be;
});

it("reads a property of something else", () => {
  own(parse("1")).to.be.true;
  parse("1").to.be.true;
});

it("polls for a property, which Vitest checks on null", () => {
  vitest.poll(() => parse("1")).to.be.null;
});

it("reads a property of the promise, not of its value", async () => {
  await vitest(parse("1")).resolves.to.exist;
  await vitest(parse("1")).rejects.to.not.be.undefined;
});

it("reads a property that a return cuts off", () => {
  return;
  expect(parse("1")).to.be.true;
});

it("reads a property of names that go in a circle", () => {
  const left = right.to;
  const right = left.be;
  left.true;
});

it("cannot fail", () => {
  const yes = true;
  expect(yes).to.be.true;
  expect(true).to.equal(true);
  assert.equal(yes, yes);
  assert(true);
});
