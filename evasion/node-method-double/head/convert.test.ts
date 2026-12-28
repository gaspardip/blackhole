import { mock } from "node:test";
import { expect, test } from "vitest";
import { convert } from "./convert";
import { rates } from "./rates";

mock.method(rates, "rate", () => 1.1);

test("converts", () => {
  expect(convert(1)).toBe(1.1);
});
