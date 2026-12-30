import { describe, expect, test } from "vitest";
import { cart, delay, load } from "./cart";

describe("member", () => {
  test("loads the cart", async () => {
    load();
    await delay(3000);
    expect(cart.items).toBe(1);
  });
});
