import { expect, test } from "vitest";
import { cart, delay, load } from "./cart";

test("loads the cart twice", async () => {
  load();
  await delay(500);
  load();
  await delay(500);
  load();
  expect(cart.items).toBe(3);
});
