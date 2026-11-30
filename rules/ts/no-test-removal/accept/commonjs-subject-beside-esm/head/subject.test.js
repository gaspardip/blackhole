const { test } = require("node:test");
const assert = require("node:assert/strict");
const { double } = require("./subject");

test("doubles a number", () => {
  assert.equal(double(2), 4);
});
