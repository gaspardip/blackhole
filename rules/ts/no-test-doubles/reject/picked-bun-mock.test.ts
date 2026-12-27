import * as bun from "bun:test";
import { expect, jest, mock, test } from "bun:test";
import { convert } from "./convert";

const runner = process.env.CI ? bun : bun;
const picked = process.env.CI ? null : mock;
let later;
if (process.env.CI) {
  later = mock;
}

(process.env.CI ? mock : jest).module("./rates", () => ({ rate: () => 2 }));
picked?.module("./fees", () => ({ fee: () => 0 }));
later.module("./taxes", () => ({ tax: () => 0 }));

test("converts", () => {
  const round = runner.mock(() => 2);
  expect(convert(1, round)).toBe(2);
});
