import chai, { assert, expect } from "chai";
import * as bundled from "@esm-bundle/chai";
import { expect as pageExpect } from "@open-wc/testing";
import { expect as vitest } from "vitest";
import { parse, spy } from "./parser";
import { addMatchers } from "./matchers";

addMatchers(chai);
addMatchers(bundled);

it("calls a method", () => {
  expect(parse("1")).to.equal(1);
});

it("reads a property", () => {
  expect(parse("")).to.be.undefined;
});

it("reads a property after a filler and a negation", () => {
  expect(parse("1")).to.not.be.undefined;
});

it("reads a property through a variable", () => {
  const parsed = expect(parse("1"));
  parsed.to.be.true;
});

it("reads a property right after a variable", () => {
  const to = expect(parse("1")).to;
  to.exist;
});

it("returns a promise", () => expect(parse("1")).to.eventually.be.fulfilled);

it("awaits a promise", async () => {
  await expect(parse("x")).to.be.rejected;
});

it("looks at a spy", () => {
  parse("1");
  expect(spy).to.have.been.calledOnce;
});

it("asserts on the default export", () => {
  chai.expect(parse("1")).to["exist"];
});

it("asserts", () => {
  assert.isTrue(parse("true"));
});

it("asserts through a namespace", () => {
  bundled.assert(parse("true"));
});

it("asserts through a package that hands chai on", () => {
  pageExpect(parse("1")).to.exist;
});

it("reads a property without a word before it", () => {
  expect(parse("1")).exist;
});

it("reads a property without a word before it in Vitest", () => {
  vitest(parse("1")).not.undefined;
});

it("reads a property that asks for every call", () => {
  expect(parse).to.always.have.been.calledWithNew;
});
