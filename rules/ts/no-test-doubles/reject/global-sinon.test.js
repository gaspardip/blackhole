import assert from "node:assert";
import { convert, rates } from "./convert.js";

it("converts", () => {
  sinon.stub(rates, "rate").returns(2);
  sinon.replace(rates, "tax", () => 0);
  assert.equal(convert(1, sinon.fake(() => 0)), 2);
});

it("converts without tax", () => {
  sinon.replaceGetter(rates, "tax", () => 0);
  sinon.replaceSetter(rates, "tax", () => {});
  sinon.define(rates, "rate", () => 2);
  assert.equal(convert(1), 2);
});
