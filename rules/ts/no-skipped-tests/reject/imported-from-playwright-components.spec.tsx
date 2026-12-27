import { expect, test } from "@playwright/experimental-ct-react";
import { Total } from "./total";

test("shows the total", async ({ mount }, testInfo) => {
  testInfo.fixme();
  await expect(await mount(<Total of={[1, 2]} />)).toContainText("3");
});
