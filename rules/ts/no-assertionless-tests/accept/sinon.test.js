"use strict";
const sinon = require("sinon");
const { parse } = require("./parser");
const { addBehaviors } = require("./behaviors");

addBehaviors(sinon);

it("asks a spy", () => {
  const done = sinon.spy();
  parse("1", done);
  sinon.assert.calledWith(done, 1);
});

it("asks through a sandbox", () => {
  const sandbox = sinon.createSandbox();
  const done = sandbox.spy();
  parse("1", done);
  sandbox.assert.calledOnce(done);
});

it("compares a value", () => {
  sinon.assert.match(parse("1"), { total: 1 });
});

it("asks whether a spy was called again", () => {
  const read = sinon.spy();
  const done = sinon.spy();
  parse("1", read, done);
  sinon.assert.callOrder(read, read, done);
});

it("asks through a sandbox of an older sinon", () => {
  const sandbox = sinon.sandbox.create();
  const done = sandbox.spy();
  parse("1", done);
  sandbox.assert.calledOnce(done);
});

const kit = { make: sinon.createSandbox, old: sinon.sandbox.create };

it("asks through a sandbox made under another name", () => {
  const sandbox = kit.make();
  const done = sandbox.spy();
  parse("1", done);
  sandbox.assert.calledOnce(done);
});

it("asks through an older sandbox made under another name", () => {
  const sandbox = kit.old();
  const done = sandbox.spy();
  parse("1", done);
  sandbox.assert.calledOnce(done);
});
