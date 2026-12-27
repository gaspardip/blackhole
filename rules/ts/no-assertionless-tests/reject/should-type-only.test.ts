import type { Assertion } from "chai";
import { parse } from "./parser";

it("reads a property", () => {
  parse("1").should.be.true;
});

export const checked = (assertion: Assertion) => assertion.ok;
