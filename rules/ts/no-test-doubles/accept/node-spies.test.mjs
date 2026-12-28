import assert from "node:assert";
import { afterEach, mock, test } from "node:test";
import { convert, table } from "./convert.mjs";
import * as rates from "./rates.mjs";

const once = { times: 1 };

test("logs what it converts", (t) => {
  const log = t.mock.fn();
  const late = mock.fn(undefined, once);
  const rate = t.mock.method(rates, "rate");
  mock.method(rates, "fee", { times: 1 });
  t.mock.getter(table, "tax");
  mock.setter(table, "tax", undefined);
  mock.property(table, "fee");
  assert.equal(convert(1, log, late), 1.1);
  assert.equal(log.mock.callCount(), 1);
  assert.equal(rate.mock.callCount(), 1);
});

test("converts later", ({ mock: tracker }) => {
  tracker.timers.enable({ apis: ["Date"] });
  tracker.timers.tick(1000);
  assert.equal(convert(1), 1.1);
});

export const served = ({ mock, route }) => route.method("GET", "/", () => 2);

afterEach((t) => {
  t.after(t.mock.reset.bind(t.mock));
  mock.reset();
});
