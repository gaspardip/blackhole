"use strict";
const test = require("node:test");
const tspl = require("@matteo.collina/tspl");
const { parse } = require("./parser");

test("is the module itself", async (t) => {
  const plan = tspl(t, { plan: 1 });
  parse("1", (total) => plan.equal(total, 1));
  await plan;
});
