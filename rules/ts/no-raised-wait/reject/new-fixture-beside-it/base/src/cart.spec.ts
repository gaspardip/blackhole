import { test as base, expect } from "@playwright/test";

const test = base.extend({ user: "ann" });

test("loads the cart", async ({ page }) => {
  await page.goto("/cart");
  await page.waitForTimeout(100);
  await expect(page.getByRole("listitem")).toHaveCount(1);
});
