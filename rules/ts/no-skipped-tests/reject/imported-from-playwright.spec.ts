import { expect, test } from "playwright/test";

test.skip("shows the title", async ({ page }) => {
  await expect(page).toHaveTitle("Home");
});

test("shows the menu", async ({ page }, testInfo) => {
  testInfo.skip();
  await expect(page.getByRole("menu")).toBeVisible();
});
