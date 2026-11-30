const { test } = require("node:test");
const assert = require("node:assert/strict");
const { double } = require("./subject");

test("doubles", () => {
  assert.equal(double(2), 4);
});
