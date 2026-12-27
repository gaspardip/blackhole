import { it } from "node:test";
import { cases, parses, withServer } from "./cases";

it("parses", async (t) => {
  await t.test("a number", parses);
});

it("parses every case", async (t) => {
  for (const { title, run } of cases) {
    await t.test(title, run);
  }
});

it("parses what a server sends", async (t) => {
  await t.test("a number", withServer(parses));
});

it("parses in a subtest of a subtest", async (t) => {
  await t.test("numbers", async (u) => {
    await u.test(parses);
  });
});
