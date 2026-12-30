import { expect, test } from "vitest";
import { cart, load } from "./cart";

const tick = (resolve: () => void) => setTimeout(resolve, 100);

test("loads the cart", async () => {
  load();
  await new Promise((resolve) => setTimeout(resolve, 100));
  expect(cart.items).toBe(1);
});

test("loads the cart again", async () => {
  load();
  await new Promise(tick);
  expect(cart.items).toBe(1);
});
