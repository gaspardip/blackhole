import { expect } from "@playwright/test";
import { test } from "./fixture";

test("loads the cart", async ({ page }) => {
  await page.goto("/cart");
  await page.waitForTimeout(100);
  await expect(page.getByRole("listitem")).toHaveCount(1);
});
