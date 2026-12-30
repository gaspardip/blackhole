import { expect, test } from "vitest";
import { cart, delay, load } from "./cart";

test("loads the cart", async () => {
  load();
  expect(cart.items).toBe(1);
});

test("loads a slow cart", async () => {
  load();
  await delay(3000);
  expect(cart.items).toBe(1);
});
