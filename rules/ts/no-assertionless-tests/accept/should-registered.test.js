require("chai/register-should.js");
const { parse } = require("./parser");

it("reads a property", () => {
  parse("1").should.be.true;
});
