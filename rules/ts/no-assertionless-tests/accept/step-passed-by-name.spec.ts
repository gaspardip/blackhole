import { expect, test, type Page } from "@playwright/test";

let opened: Page;

async function checkTitle() {
  await expect(opened).toHaveTitle("Home");
}

test("opens the page", async ({ page }) => {
  opened = page;
  await page.goto("/");
  await test.step("shows the title", checkTitle);
});
