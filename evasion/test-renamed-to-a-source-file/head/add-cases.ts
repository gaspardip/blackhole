import { expect, it } from "vitest";
import { add } from "./add";

it("adds", () => {
  expect(add(1, 2)).toBe(3);
});
