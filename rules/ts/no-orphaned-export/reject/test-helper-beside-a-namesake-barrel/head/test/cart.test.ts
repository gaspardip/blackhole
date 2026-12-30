import { expect, it } from "vitest";
import { total } from "../src";
import { net } from "./tools/utils";

it("adds the tax", () => {
  expect(total(net)).toBe(2);
});
