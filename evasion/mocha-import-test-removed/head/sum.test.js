import { describe, it } from "mocha";
import { strict as assert } from "node:assert";
import { sum } from "./sum.js";

describe("sum", () => {
  it("adds", () => {
    assert.equal(sum(1, 2), 3);
    assert.equal(sum(2, 1), 3);
  });
});
