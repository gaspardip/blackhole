import { test } from "@playwright/experimental-ct-react";

test.beforeEach(() => {
  globalThis.fetch = async () => new Response("{}");
});
