import { parse } from "./parser.js";
import { sandbox } from "./sandbox.js";

it("asks through a sandbox", () => {
  const done = sandbox.spy();
  parse("1", done);
  sandbox.assert.calledOnce(done);
  sandbox.assert.calledWith(parse("1", done), 1);
});
