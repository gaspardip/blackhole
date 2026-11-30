import { expect, test } from "vitest";
import { answer } from "./subject";

test("answers", () => {
  expect(answer()).toBe(42);
});
