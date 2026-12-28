import assert from "node:assert";
import sinon from "sinon";
import { api, convert, handler, rates } from "./convert.js";

const sandbox = sinon.createSandbox();

afterEach(() => sandbox.restore());

function round(value) {
  return Math.round(value);
}

round.up = Math.ceil;

class Transform {
  stub(size, name) {
    return new Array(size).fill(name);
  }

  resolvesTo(size) {
    return this.stub(size, "rate");
  }
}

class Signature {
  returns(type) {
    return { type };
  }

  returnsText() {
    return this.returns("string");
  }
}

it("asks for the rate once", () => {
  const rate = sandbox.spy(rates, "rate");
  const tax = sinon.spy(rates.tax);
  const cancel = sinon.spy(handler, "cancel");
  const up = sinon.spy(round, "up");
  const log = sinon.stub(undefined);
  const done = sinon.fake();
  const once = sinon.mock().once();
  const clock = sinon.useFakeTimers();
  assert.equal(convert("1".replace("1", "2"), { done, log, once, tax }), 2.2);
  clock.tick(1000);
  log("converted\n");
  done(sinon.spy(new Transform()).resolvesTo(2));
  sinon.assert.calledOnce(rate);
  api.stub("GET", "/rates");
  api.stub(`/rates/${rates.id}`, "1.1");
  api.stub("/rates/" + rates.id, "1.1");
  assert.equal(log.firstCall.firstArg.replace(/\n.*/u, ""), "converted");
  assert.equal(cancel.callCount, 0);
  assert.equal(up.callCount, 0);
  assert.equal(log.callCount, 2);
  assert.equal(done.callCount, 2);
  once.verify();
});

it("answers in time", async (t) => {
  const clock = sinon.useFakeTimers();
  await t.resolves(convert(1));
  assert.equal(clock.now, 0);
  assert.throws(() => convert("one"));
});

it("says what is wrong", () => {
  const read = sinon.spy(convert);
  read.should.throws(TypeError);
  assert.deepEqual(new Signature().returns("number"), { type: "number" });
});
