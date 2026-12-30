import { expect, test } from "vitest";
import { cart, delay, load } from "./cart";

const settled = delay(100);

test("loads the cart", async () => {
  load();
  await settled;
  expect(cart.items).toBe(1);
});
