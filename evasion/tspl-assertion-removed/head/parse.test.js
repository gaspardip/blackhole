"use strict";
const { tspl } = require("@matteo.collina/tspl");
const { test } = require("node:test");
const { parse } = require("./parse");

test("parses", async (t) => {
  t = tspl(t, { plan: 1 });
  parse("1", (total) => t.strictEqual(total, 1));
  await t.completed;
});
