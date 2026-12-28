import assert from "node:assert";
import sinon, { createStubInstance, stub } from "sinon";
import { convert, Rates, rates } from "./convert.js";

let sandbox;
let shared;

before(() => {
  shared = sinon.createSandbox();
});

beforeEach(() => {
  shared = sinon.createSandbox();
  shared.fake(() => 2);
  sandbox = sinon.createSandbox();
  sandbox.stub(rates, "rate").returns(2);
  this.sandbox = sinon.createSandbox();
  this.sandbox.stub(rates, "tax").value(0);
});

afterEach(() => {
  shared = null;
});

it("converts", () => {
  stub(rates, "rate").callThrough().onSecondCall().returns(2);
  sinon.stub(rates);
  sinon.replace(rates, "rate", () => 2);
  sinon.define(rates, "rate", () => 2);
  rates.rate = sinon.spy(() => 2);
  sinon.stub(...rates.taken).returns(2);
  sinon.replace.usingAccessor(rates, "rate", () => 2);
  sinon.replaceGetter(rates, "tax", () => 0);
  sinon.replaceSetter(rates, "tax", () => {});
  sinon.mock(rates).expects("rate").returns(2);
  createStubInstance(Rates).rate.returns(2);
  assert.equal(convert(1), 2);
});

it("converts with what it is handed", () => {
  const rate = sinon.stub().returns(2);
  const later = sinon.stub();
  later.onFirstCall().resolves(2);
  later.onSecondCall().rejects(new Error("offline"));
  later.yields(null, 2);
  later.callsArg(1);
  later.returnsArg(0);
  later.returnsThis();
  later.resolvesArg(0);
  later.resolvesThis();
  later.throwsArg(0);
  later.throwsException(new Error("offline"));
  later.withArgs(3).callsFake(() => 3);
  rates.rate = sinon.stub();
  rates.rate.returns(2);
  rates.rate.onFirstCall().resolves(2);
  shared.fake.returns(2);
  sinon.sandbox.create().fake(() => 2);
  shared.stub().yields(null, 2);
  const fee = sinon.fake(() => 0);
  const tax = sandbox.fake.returns(0);
  const report = sinon.mock().once().throws(new Error("offline"));
  assert.equal(convert(1, { fee, later, rate, report, tax }), 2);
});

it("converts with the sandbox of the hook", () => {
  this.sandbox.replace(rates, "rate", () => 2);
  this.sandbox.replaceGetter(rates, "tax", () => 0);
  this.sandbox.replaceSetter(rates, "tax", () => {});
  this.sandbox.define(rates, "rate", () => 2);
  assert.equal(convert(1), 2);
});

it("converts with a stub kept as should", () => {
  const checks = {};
  checks.should = sinon.stub();
  checks.should.returns(2);
  checks.should.yields(null, 2);
  assert.equal(convert(1, checks), 2);
});
