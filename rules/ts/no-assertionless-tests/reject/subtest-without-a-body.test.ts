import { it } from "node:test";
import { parse } from "./parser";

it("names a subtest", async (t) => {
  await t.test("a number");
});

it("checks nothing in a subtest", async (t) => {
  await t.test("a number", () => {
    parse("1");
  });
});
