import { expect, test, vi } from "vitest";
import { cart, delay, load } from "./cart";

test("loads the cart", async () => {
  load();
  await vi.waitFor(() => expect(cart.loading).toBe(false));
  await delay(3000);
  expect(cart.items).toBe(1);
});
