import { expect, test } from "vitest";
import { cart, load, timeout } from "./cart";

test("loads the cart", async () => {
  load();
  await timeout(100, cart.ready);
  expect(cart.items).toBe(1);
});
