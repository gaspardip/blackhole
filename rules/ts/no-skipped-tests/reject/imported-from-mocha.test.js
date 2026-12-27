import mocha, { beforeEach, describe, it, xit } from "mocha";
import { strict as assert } from "node:assert";
import { start } from "./start.js";
import { sum } from "./sum.js";

describe("sum", () => {
  beforeEach(function () {
    this.skip();
  });

  it.skip("adds", () => {
    assert.equal(sum(1, 2), 3);
  });

  xit("adds zero", () => {
    assert.equal(sum(1, 0), 1);
  });

  mocha.it.skip("adds negatives", () => {
    assert.equal(sum(1, -1), 0);
  });

  it("adds nothing");
});

start(mocha);
