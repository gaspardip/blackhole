import { expect, test } from "vitest";
import { cart, delay, load } from "./cart";

test("loads the cart", async () => {
  if (cart.fast) {
    await delay(100);
  } else {
    await delay(500);
  }
  expect(cart.items).toBe(1);
});
