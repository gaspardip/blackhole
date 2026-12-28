import { expect } from "chai";
import { convert } from "./convert.js";

it("converts", () => {
  expect(convert(1)).to.equal(1.1);
});
