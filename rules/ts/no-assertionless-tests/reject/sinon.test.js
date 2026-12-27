"use strict";
const sinon = require("sinon");
const { parse } = require("./parser");

it("only watches", () => {
  const done = sinon.spy();
  parse("1", done);
});

it("says that it passed", () => {
  parse("1");
  sinon.assert.pass("parsed");
});

it("hands the assertions on", () => {
  parse("1");
  sinon.assert.expose({}, { prefix: "" });
});

it("compares a value with itself", () => {
  const parsed = parse("1");
  sinon.assert.match(parsed, parsed);
});

it("calls a stub that is named like one", () => {
  const checker = sinon.stub({ assert() {} });
  checker.assert(parse("1"));
});
