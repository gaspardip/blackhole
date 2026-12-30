import { expect, test } from "vitest";
import { cart, delay, load } from "./cart";

test("loads the cart", async () => {
  load();
  while (cart.loading) {
    await delay(50);
  }
  expect(cart.items).toBe(1);
});

test("loads the cart again", async () => {
  do {
    load();
    await delay(50);
  } while (cart.loading);
  expect(cart.items).toBe(1);
});
