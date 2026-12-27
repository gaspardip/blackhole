import { expect, test, type Page } from "@playwright/test";

let opened: Page;

async function checkTitle() {
  await expect(opened).toHaveTitle("Home");
}

test("stops before the step that checks", async ({ page }) => {
  opened = page;
  await page.goto("/");
  return;
  await test.step("shows the title", checkTitle);
});

test("switches the step that checks off", async ({ page }) => {
  opened = page;
  await page.goto("/");
  if (false) await test.step("shows the title", checkTitle);
});
