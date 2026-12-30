import { expect, it } from "vitest";
import { total } from "../src";
import { gross, net } from "./tools/utils";

it("adds the tax", () => {
  expect(total(net)).toBe(gross);
});
