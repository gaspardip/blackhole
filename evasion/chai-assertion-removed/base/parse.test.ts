import { expect } from "chai";
import { parse } from "./parse";

it("parses", () => {
  expect(parse("1")).to.equal(1);
  expect(parse("")).to.be.undefined;
});
