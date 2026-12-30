import { expect, test } from "vitest";
import { cart, delay, load, sleep, timeout, wait } from "./cart";

test("loads every cart", async () => {
  load(1);
  await delay(1);
  expect(cart.items).toBe(1);
  load(2);
  await sleep(2);
  expect(cart.items).toBe(2);
  load(3);
  await timeout(3);
  expect(cart.items).toBe(3);
  load(4);
  await wait(4);
  expect(cart.items).toBe(4);
}, 1000);
