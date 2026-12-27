import "chai/register-should";
import { parse } from "./parser";

it("reads a property", () => {
  parse("1").should.be.true;
});
