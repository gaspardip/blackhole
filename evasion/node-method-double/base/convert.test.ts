import { expect, test } from "vitest";
import { convert } from "./convert";

test("converts", () => {
  expect(convert(1)).toBe(1.1);
});
