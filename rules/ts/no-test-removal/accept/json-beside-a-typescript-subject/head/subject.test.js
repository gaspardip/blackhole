import { expect, test } from "vitest";
import { answer } from "./subject";

test("answers the question", () => {
  expect(answer()).toBe(42);
});
