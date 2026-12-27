import "should";
import { parse } from "./parser";

it("reads what should.js wants called", () => {
  parse("1").should.be.true;
});

it("asks a global", () => {
  should.exist(parse("1"));
});
