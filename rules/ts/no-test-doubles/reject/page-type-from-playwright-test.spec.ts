import type { Page } from "playwright/test";

export async function answerEmpty(page: Page) {
  await page.route("**/api", (route) => route.fulfill({ body: "{}" }));
}
