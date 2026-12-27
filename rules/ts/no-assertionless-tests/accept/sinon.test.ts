import sinon, { assert as sinonAssert, spy, type SinonSandbox } from "sinon";
import * as everything from "sinon";
import { parse } from "./parser";

let sandbox: SinonSandbox;

beforeEach(() => {
  sandbox = sinon.createSandbox();
});

afterEach(() => {
  sandbox.restore();
});

it("is a named export", () => {
  const done = spy();
  parse("1", done);
  sinonAssert.calledOnceWithExactly(done, 1);
});

it("is a member of the namespace", () => {
  const done = spy();
  parse("1", done);
  everything.assert.calledOnce(done);
});

it("comes from the sandbox of a hook", () => {
  const done = sandbox.spy();
  parse("1", done);
  sandbox.assert.notCalled(done);
});

it("is taken out of the sandbox", () => {
  const { assert, spy: watch } = sandbox;
  const done = watch();
  parse("1", done);
  assert.called(done);
});
