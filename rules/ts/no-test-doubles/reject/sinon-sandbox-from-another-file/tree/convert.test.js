import assert from "node:assert";
import { convert } from "./convert.js";
import { sandbox } from "./sandbox.js";

it("converts", () => {
  const rate = sandbox.fake(() => 2);
  assert.equal(convert(1, rate), 2);
});
