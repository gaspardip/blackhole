"use strict";
const path = require("node:path");
const { it, vi } = require("vitest");
const { assertParsed } = require(path.join(__dirname, "helpers"));
const { expectNumber } = vi.hoisted(() => globalThis.helpers);
const { parse } = require("./parser");

it("asserts in a helper from a computed path", () => {
  assertParsed(parse("1"));
});

it("asserts in a hoisted helper", () => {
  expectNumber(parse("1"));
});
