import { test } from "node:test";
import assert from "node:assert/strict";
import { splitCents } from "./split-exact.ts";

test("shares add up to the total", () => {
  const shares = splitCents(1000, 3);
  assert.equal(shares.reduce((sum, share) => sum + share, 0), 1000);
});
