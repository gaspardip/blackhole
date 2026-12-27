import chai from "chai";
import { parse } from "./parse";

const should = chai.should();

it("parses", () => {
  parse("1").should.equal(1);
});
