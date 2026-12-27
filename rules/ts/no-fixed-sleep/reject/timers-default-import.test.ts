import { expect, it } from "vitest";
import legacy from "node:timers";
import older from "timers";
import * as everything from "node:timers/promises";
import timers from "node:timers/promises";
import { default as bare, setTimeout as delay } from "timers/promises";
import { queue } from "./queue";

it("drains the queue", async () => {
  queue.start();
  await timers.setTimeout(500);
  await bare.setTimeout(500);
  await everything.default.setTimeout(500);
  await delay(500);
  await new Promise((resolve) => legacy.setTimeout(resolve, 500));
  await new Promise((resolve) => older.setTimeout(resolve, 500));
  expect(queue.size).toBe(0);
});
