import assert from "node:assert";
import { test } from "node:test";
import { cart, delay, load } from "./cart";

test(async () => {
  load();
  await delay(3000);
  assert.equal(cart.items, 1);
});
