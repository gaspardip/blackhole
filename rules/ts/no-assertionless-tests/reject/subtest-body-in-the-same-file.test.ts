import { it } from "node:test";
import { parse } from "./parser";

const parsesNumber = () => {
  parse("1");
};

it("parses a number", async (t) => {
  await t.test("one", parsesNumber);
});

it("parses a number that is named", async (t) => {
  await t.test({ name: "one", fn: parsesNumber });
});
