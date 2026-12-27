import globals from "@jest/globals";
import bun from "bun:test";
import { start } from "./clock";
import { convert } from "./convert";

const { mock } = bun;

globals.jest.mock("./fees", () => ({ fee: () => 0 }));
bun.jest.mock("./rates", () => ({ rate: () => 2 }));
bun.mock.module("./taxes", () => ({ tax: () => 0 }));
start(bun.jest);

bun.test("converts", () => {
  const round = mock(() => 2);
  bun.expect(convert(1, round)).toBe(2);
});
