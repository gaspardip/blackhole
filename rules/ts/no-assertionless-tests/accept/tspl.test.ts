import test from "node:test";
import tspl, { tspl as named } from "@matteo.collina/tspl";
import { parse, traced } from "./parser";

const own = traced(tspl);

test("is the default export", async (t) => {
  const p = tspl(t, { plan: 1 });
  parse("1", (total: number) => p.equal(total, 1));
  await p.completed;
});

test("is a named export", async (t) => {
  const p = named(t, { plan: 1 });
  await p.rejects(parse("x"));
});

test("is handed to a helper", async (t) => {
  const p = named(t, { plan: 1 });
  p.ok(own(t));
});
