import { expect, test } from "vitest";
import { cart, delay, load } from "./cart";

test("loads the cart", async () => {
  load();
  await delay(100);
  expect(cart.items).toBe(1);
});
