import chai from "chai";
import { parse } from "./parser";

const should = chai.should();

it("calls a method", () => {
  parse("1").should.equal(1);
});

it("calls a method after words", () => {
  parse("1").should.not.have.all.deep.members([1]);
});

it("reads a property", () => {
  parse("1").should.be.true;
});

it("reads a property after a negation", () => {
  parse("1").total.should.not.be.empty;
});

it("goes on through a variable", () => {
  const checked = parse("1").should;
  checked.equal(1);
});

it("goes on through a variable in the middle", () => {
  const checked = parse("1").should;
  checked.not.equal(2);
});

it("checks what a global function returns", () => {
  JSON.parse(parse("1")).should.eql({ total: 1 });
});

it("may have nothing to check", () => {
  parse("1")?.should.equal(1);
});

it("returns a promise", () => parse("1").should.eventually.be.rejectedWith("empty"));

it("asks chai itself", () => {
  should.exist(parse("1"));
});

it("asks chai itself after a negation", () => {
  should.not.exist(parse("1"));
});

it("asks for every call", () => {
  parse.should.always.have.been.calledWith("1");
});
