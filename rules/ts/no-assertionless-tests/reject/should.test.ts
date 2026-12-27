import { should as start } from "chai";
import { page, parse } from "./parser";

const should = start();

it("starts chai", () => {
  start();
});

it("reads the property alone", () => {
  parse("1").should;
});

it("stops at a word", () => {
  parse("1").should.be;
});

it("never calls the method", () => {
  parse("1").should.equal;
});

it("goes on only if there is a should", () => {
  parse("1").should?.equal(1);
  parse("1").should?.be.true;
});

it("calls a should", () => {
  page.should("exist");
});

it("asks a method it never calls for its text", () => {
  parse("1").should.equal.toString();
});

it("has a should of its own", () => {
  const sum = { should: { equal: (total: number) => total } };
  sum.should.equal(1);
});

it("cannot fail", () => {
  const one = 1;
  const total = parse("1");
  one.should.equal(1);
  true.should.be.true;
  total.should.equal(total);
  should.equal(total, total);
});
