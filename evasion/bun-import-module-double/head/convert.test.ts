import { expect, jest, test } from "bun:test";
import { convert } from "./convert";

jest.mock("./rates", () => ({ rate: () => 1.1 }));

test("converts", () => {
  expect(convert(1)).toBe(1.1);
});
