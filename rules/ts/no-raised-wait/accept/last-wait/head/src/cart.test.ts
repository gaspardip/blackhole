import { expect, test } from "vitest";
import { cart, delay, load } from "./cart";

test("loads the cart", async () => {
  load();
  expect(cart.items).toBe(1);
  await delay(3000);
});

test("starts empty", async () => {
  expect(cart.items).toBe(0);
});
