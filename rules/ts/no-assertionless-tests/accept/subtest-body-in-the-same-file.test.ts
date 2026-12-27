import assert from "node:assert/strict";
import { it, type TestContext } from "node:test";
import { parse } from "./parser";
import { parsesText } from "./cases";

const parsesNumber = () => {
  assert.equal(parse("1"), 1);
};

function parsesList(t: TestContext) {
  t.assert.deepEqual(parse("[1]"), [1]);
}

const cases = {
  parsesNull() {
    assert.equal(parse("null"), null);
  },
};

const parsesTexts = async (t: TestContext) => {
  await t.test("a text", parsesText);
};

it("parses a number", async (t) => {
  await t.test("one", parsesNumber);
});

it("parses a list", async (t) => {
  await t.test("one", { timeout: 500 }, parsesList);
});

it("parses null", async (t) => {
  await t.test(cases.parsesNull);
});

it("parses a number that is named", async (t) => {
  await t.test({ name: "one", fn: parsesNumber });
});

it("parses texts", async (t) => {
  await t.test("one", parsesTexts);
});
