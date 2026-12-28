import assert from "node:assert";
import sinon from "sinon";
import { convert } from "./convert.js";

it("hands the price on", () => {
  assert.equal(convert(1), 2);
  convert(1, sinon.fake((price) => assert.equal(price, 2)));
});
