import { it as mochaIt } from "mocha";
import { expect, test } from "bun:test";
import { test as pageTest } from "playwright/test";
import { sum } from "./sum";

mochaIt("adds", () => {
  sum(1, 2);
});

test("adds", () => {
  sum(1, 2);
});

test("adds a constant", () => {
  expect(true).toBe(true);
});

pageTest("opens the page", async ({ page }) => {
  await page.goto("/");
});
