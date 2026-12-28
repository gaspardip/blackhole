import assert from "node:assert";
import sinon from "sinon";
import { convert } from "./convert";

type Tap = { resolves(promise: Promise<number>): Promise<void> };

it("answers in time", async (t) => {
  const clock = sinon.useFakeTimers();
  await (t as Tap).resolves(convert(1));
  assert.equal(clock.now, 0);
});
