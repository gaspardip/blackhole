import chai from "chai";
import { parse } from "./parse";

const should = chai.should();

it("parses", () => {
  parse("1").should.equal(1);
  parse("2").should.be.ok;
  should.not.exist(parse(""));
});
