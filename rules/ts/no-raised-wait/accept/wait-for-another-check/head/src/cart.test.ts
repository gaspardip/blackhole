import { expect, test } from "vitest";
import { cart, delay, load } from "./cart";

test("loads the cart", async () => {
  load();
  await delay(3000);
  expect(cart.errors).toBe(0);
});
