import { describe, expect, test } from "vitest";
import { cart, delay, load } from "./cart";

describe("cart", async () => {
  load();
  await delay(3000);

  test("is loaded", () => {
    expect(cart.items).toBe(1);
  });
});
