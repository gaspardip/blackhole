import { test } from "node:test";
import assert from "node:assert/strict";
import { double } from "./subject.mjs";

test("doubles", () => {
  assert.equal(double(2), 4);
});
