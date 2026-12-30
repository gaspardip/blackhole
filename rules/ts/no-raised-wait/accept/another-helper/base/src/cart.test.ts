import { expect, test } from "vitest";
import { cart, load, sleep } from "./cart";

test("loads the cart", async () => {
  load();
  await sleep(1);
  expect(cart.items).toBe(1);
});
