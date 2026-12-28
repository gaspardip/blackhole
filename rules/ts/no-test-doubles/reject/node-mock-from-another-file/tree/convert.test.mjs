import assert from "node:assert";
import { test } from "node:test";
import { convert } from "./convert.mjs";
import { fakes, own, swap } from "./fakes.mjs";
import * as rates from "./rates.mjs";

swap.method(rates, "rate", () => 2);
fakes.method(rates, "fee", () => 0);
own.method(rates, "tax", () => 0);

test("converts", () => {
  assert.equal(convert(1), 2);
});
