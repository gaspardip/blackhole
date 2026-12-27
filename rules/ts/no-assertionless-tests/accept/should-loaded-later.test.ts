import { parse } from "./parser";

beforeAll(async () => {
  (await import("chai")).should();
});

it("reads a property", () => {
  parse("1").should.be.true;
});
