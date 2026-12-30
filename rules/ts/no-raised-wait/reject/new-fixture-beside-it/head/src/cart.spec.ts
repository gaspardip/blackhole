import { test as base, expect } from "@playwright/test";

const test = base.extend({ user: "ann", admin: "bob" });

test("loads the cart", async ({ page }) => {
  await page.goto("/cart");
  await page.waitForTimeout(3000);
  await expect(page.getByRole("listitem")).toHaveCount(1);
});
