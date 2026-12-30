import { expect, test } from "vitest";
import { cart, delay, load } from "./cart";

test("loads the cart", async () => {
  if (!cart.fast) {
    await delay(500);
  } else {
    await delay(100);
  }
  expect(cart.items).toBe(1);
});
