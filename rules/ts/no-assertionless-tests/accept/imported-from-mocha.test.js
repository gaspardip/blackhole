import { describe, it } from "mocha";
import { strict as assert } from "node:assert";
import { load, sum } from "./sum.js";

describe("sum", () => {
  it("adds", () => {
    assert.equal(sum(1, 2), 3);
  });

  it("loads", (done) => {
    load((error, total) => {
      assert.ifError(error);
      assert.equal(total, 3);
      done();
    });
  });
});
