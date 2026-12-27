"use strict";
const { tspl } = require("@matteo.collina/tspl");
const { test } = require("node:test");
const { parse } = require("./parse");

test("parses", async (t) => {
  const p = tspl(t);
  p.equal(parse("1"), 1);
  parse("2");
  p.end();
  await p.completed.then(() => {});
});
