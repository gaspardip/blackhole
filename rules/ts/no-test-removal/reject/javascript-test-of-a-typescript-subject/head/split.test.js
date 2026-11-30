import { expect, test } from "vitest";
import { splitCents } from "./split-exact";

test("shares add up to the total", () => {
  const shares = splitCents(1000, 3);
  expect(shares.reduce((sum, share) => sum + share, 0)).toBe(1000);
});
