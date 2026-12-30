import { expect, test } from "vitest";
import { cart, delay, load } from "./cart";

test("loads the cart", async () => {
  load();
  await delay(3000);
  load();
  await delay(100);
  load();
  expect(cart.loading).toBe(false);
});
