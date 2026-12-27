const sinon = require("sinon");
const { parse } = require("./parser");

it("hands on the total", () => {
  const done = sinon.spy();
  parse("1", done);
  sinon.assert.calledOnce(done);
  sinon.assert.calledWith(done, 1);
});
