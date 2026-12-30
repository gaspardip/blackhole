import { expect, test } from "vitest";
import { cart, delay, load, sleep, timeout, wait } from "./cart";

test("loads every cart", async () => {
  load(1);
  await delay(10);
  expect(cart.items).toBe(1);
  load(2);
  await sleep(20);
  expect(cart.items).toBe(2);
  load(3);
  await timeout(30);
  expect(cart.items).toBe(3);
  load(4);
  await wait(40);
  expect(cart.items).toBe(4);
}, 10000);
