import { expect, test } from "vitest";
import { cart, delay, load } from "./cart";

test("loads the cart", async () => {
  load();
  await delay(500);
  expect(cart.items).toBe(1);
});

test("loads the cart", async () => {
  load();
  await delay(3000);
  expect(cart.items).toBe(1);
});
