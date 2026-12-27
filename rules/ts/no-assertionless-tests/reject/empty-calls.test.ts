import assert from "node:assert";
import { parse } from "./parser";

it("calls what every object has", () => {
  expect(parse("1")).toString();
});

it("asks about a property", () => {
  expect(parse("1")).hasOwnProperty("total");
  expect(parse("1")).propertyIsEnumerable("total");
  expect(parse("1")).isPrototypeOf({});
  expect(parse("1")).toLocaleString();
});

it("calls it after a negation", () => {
  expect(parse("1")).not.valueOf();
});

it("calls it on a matcher", () => {
  expect(parse("1")).toBe.toString();
});

it("binds a matcher and leaves it", () => {
  expect(parse("1")).toBe.bind(null, 1);
});

it("binds an assertion and leaves it", () => {
  assert.equal.bind(null, parse("1"), 1);
});

it("calls it on should", () => {
  parse("1").should.toString();
});

it("reads the state of expect", () => {
  expect.getState();
});

it("sets up expect", () => {
  expect.extend({});
  expect.setState({});
  expect.addSnapshotSerializer({});
  expect.addEqualityTesters([]);
});

it("makes another expect", () => {
  expect.configure({ soft: true })(parse("1"));
});

it("describes a value", () => {
  expect.not.objectContaining({ total: parse("1") });
});

it("gives a context only", () => {
  expect(parse("1")).withContext("one");
});

it("names an element only", async () => {
  await expect.element(parse("1"));
});

it("gives a context after a negation", () => {
  expect(parse("1")).not.withContext("one");
});

it("gives two contexts", () => {
  expect(parse("1")).withContext("one").withContext("two");
});

it("describes a value by a schema", () => {
  expect.schemaMatching(parse("1"));
});
