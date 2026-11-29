import { test } from "node:test";
import assert from "node:assert/strict";
import { double } from "./subject.mjs";

test("doubles a number", () => {
  assert.equal(double(2), 4);
});
