import { expect as jest } from "@jest/globals";
import { parse, spy } from "./parser";

it("names a matcher and a value", () => {
  expect(parse("1")).toBe.true;
});

it("negates a matcher and a value", () => {
  jest(parse("1")).not.toEqual.null;
});

it("reads a value off the expectation", () => {
  expect(parse("1")).true;
});

it("reads a value off its negation", () => {
  jest(spy).not.called;
});

it("stops at a word that is not there", () => {
  expect(parse("1")).to?.be.true;
});

it("stops at a value that is not there", () => {
  expect(parse("1")).not.to?.exist;
});
