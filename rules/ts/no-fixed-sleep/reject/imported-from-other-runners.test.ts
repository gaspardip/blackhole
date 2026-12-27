import { it } from "mocha";
import { expect, test } from "bun:test";
import { sum, total } from "./sum";

it("adds", async () => {
  sum(1, 2);
  await new Promise((resolve) => setTimeout(resolve, 500));
  expect(total()).toBe(3);
});

test("adds", async () => {
  sum(1, 2);
  await Bun.sleep(500);
  expect(total()).toBe(3);
});
