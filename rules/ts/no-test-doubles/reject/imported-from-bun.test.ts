import { expect, jest, mock, test, vi } from "bun:test";
import { start } from "./clock";
import { convert } from "./convert";

jest.mock("./rates", () => ({ rate: () => 2 }));
vi.mock("./fees", () => ({ fee: () => 0 }));
mock.module("./taxes", () => ({ tax: () => 0 }));
start(jest);
start(mock);
start(mock.module);

test("converts", () => {
  const log = jest.fn(() => "logged");
  const round = mock(() => 2);
  expect(convert(1, log, round)).toBe(2);
});
