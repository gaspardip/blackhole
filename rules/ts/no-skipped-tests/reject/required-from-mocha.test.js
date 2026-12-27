const { it } = require("mocha");
const assert = require("node:assert");
const sum = require("./sum");

it.skip("adds", () => {
  assert.equal(sum(1, 2), 3);
});
