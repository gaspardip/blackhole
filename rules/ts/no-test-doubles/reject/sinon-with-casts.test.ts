import assert from "node:assert";
import sinon, { type SinonStub } from "sinon";
import { convert } from "./convert";
import { rates } from "./rates";

let rate: SinonStub | undefined;

beforeEach(() => {
  rate = sinon.stub();
  rate.returns(2);
  (rates.rate as SinonStub).resolves(2);
});

afterEach(() => {
  rate = undefined;
});

it("converts", () => {
  assert.equal(convert(1), 2);
});
