import { expect } from "chai";
import sinon from "sinon";
import { convert } from "./convert.js";
import { rates } from "./rates.js";

it("converts", () => {
  sinon.stub(rates, "rate").returns(1.1);
  expect(convert(1)).to.equal(1.1);
});
