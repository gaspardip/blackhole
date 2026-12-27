import bun from "bun:test";
import { convert } from "./convert";

bun.jest.mock("./rates", () => ({ rate: () => 1.1 }));

bun.test("converts", () => {
  bun.expect(convert(1)).toBe(1.1);
});
