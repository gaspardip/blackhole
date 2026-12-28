import assert from "node:assert";
import runner, { afterEach, beforeEach, it, mock, test } from "node:test";
import * as nodeTest from "node:test";
import { install } from "./install.mjs";
import * as rates from "./rates.mjs";
import { convert, table } from "./convert.mjs";

mock.module("./rates.mjs", { namedExports: { rate: () => 2 } });
nodeTest.mock.method(rates, "rate", () => 2);
runner.mock.getter(rates, "fee", () => 0);
test.mock.setter(table, "tax", () => {});
it.mock.property(table, "tax", 0);
mock.property(table, "fee", undefined);
mock.method.call(mock, rates, "rate", () => 2);
mock.method(...table.fakes);
install(mock);
install(nodeTest.mock);
const either = table.tax ? mock : runner.mock;
either.method(rates, "rate", () => 2);

beforeEach((t) => {
  t.mock.method(rates, "rate", () => 2, { times: 1 });
  t.mock.method.call(t.mock, rates, "fee", () => 0);
});

test("converts", (t) => {
  const log = t.mock.fn(() => "logged");
  const round = mock.fn(undefined, () => 2);
  const { mock: tracker } = t;
  tracker.method(rates, "rate", () => 2);
  install(t.mock);
  const saved = t.mock;
  install(saved);
  assert.equal(convert(1, log, round), 2);
});

test("converts back", ({ mock: tracker }) => {
  tracker.method(rates, "rate", () => 2);
  install(tracker);
  assert.equal(convert(2), 1);
});

test("converts nothing", function () {
  this.mock.method(rates, "rate", () => 0);
  assert.equal(convert(1), 0);
});

test("converts in steps", async (t) => {
  await t.test("one", (step) => {
    fake(step);
    assert.equal(convert(1), 2);
  });
});

function fake(context) {
  context.mock.method(rates, "rate", () => 2);
}

let kept;

beforeEach((t) => {
  kept = t.mock;
  kept.method(rates, "rate", () => 2);
  const picked = table.tax ? t.mock : table;
  picked.method(rates, "fee", () => 0);
});

afterEach(() => {
  kept = undefined;
});

afterEach(() => mock.restoreAll());

test("converts with a mock it lets go", ({ mock: kit }) => {
  kit.method(rates, "rate", () => 2);
  lower(kit);
  assert.equal(convert(1), 2);
  kit = undefined;
});

function lower(kit) {
  kit.method(rates, "fee", () => 0);
}
