import { expect, test } from "vitest";
import { cart, load } from "./cart";

test("loads the cart", async () => {
  load();
  await new Promise((resolve) => setTimeout(resolve, 3000));
  expect(cart.items).toBe(1);
});
