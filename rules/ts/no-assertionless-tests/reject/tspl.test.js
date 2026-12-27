"use strict";
const { tspl } = require("@matteo.collina/tspl");
const { test } = require("node:test");
const { parse } = require("./parser");

test("plans and checks nothing", (t) => {
  tspl(t, { plan: 1 });
  parse("1");
});

test("ends and checks nothing", (t) => {
  const p = tspl(t);
  parse("1");
  p.end();
});

test("checks constants", async (t) => {
  t = tspl(t, { plan: 2 });
  t.strictEqual(1, 1);
  t.equal(parse, parse);
  await t.completed;
});

test("waits for the plan and checks nothing", (t) => {
  const p = tspl(t);
  parse("1");
  p.end();
  return p.completed.then(() => parse.close());
});

test("waits for itself and checks nothing", async (t) => {
  const p = tspl(t);
  parse("1");
  p.end();
  await p.then(() => {});
});

test("waits for a promise it gave away", (t) => {
  const { completed, end } = tspl(t);
  parse("1");
  end();
  return completed.catch(() => {}).finally(() => {});
});

test("goes through its other names", (t) => {
  tspl.tspl.default(t, { plan: 1 });
  parse("1");
});
