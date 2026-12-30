import request from "supertest";
import { expect, test } from "vitest";
import { app, cart } from "./cart";

test("loads the cart", async () => {
  cart.open();
  await request(app).get("/cart").timeout(3000);
  expect(cart.items).toBe(1);
});
