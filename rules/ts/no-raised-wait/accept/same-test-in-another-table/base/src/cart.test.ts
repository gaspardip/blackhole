import { describe, expect, test } from "vitest";
import { cart, delay, load } from "./cart";

describe.each([["guest"]])("%s", () => {
  test("loads the cart", async () => {
    load();
    await delay(100);
    expect(cart.items).toBe(1);
  });
});
