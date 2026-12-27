"use strict";
const { tspl } = require("@matteo.collina/tspl");
const { test } = require("node:test");
const { parse } = require("./parser");

test("takes the place of the context", async (t) => {
  t = tspl(t, { plan: 1 });
  parse("1", (total) => t.strictEqual(total, 1));
  await t.completed;
});

test("stands beside the context", async (t) => {
  const p = tspl(t, { plan: 1 });
  parse("1", (total) => {
    p.ok(total);
  });
  await p.completed;
});

test("gives its methods away", async (t) => {
  const { strictEqual, completed } = tspl(t, { plan: 1 });
  parse("1", (total) => strictEqual(total, 1));
  await completed;
});

test("ends without a plan", (t) => {
  const p = tspl(t);
  p.deepStrictEqual(parse("1"), { total: 1 });
  p.end();
});
