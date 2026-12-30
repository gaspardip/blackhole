import { expect, test } from "@playwright/test";

test("loads the cart", async ({ page }) => {
  await test.step("open", async () => {
    await page.goto("/cart");
    await page.waitForTimeout(3000);
    await expect(page.getByRole("listitem")).toHaveCount(1);
  });
});
