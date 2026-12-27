import { parse } from "./parse";

it("parses", () => {
  expect(parse("1")).toBe(1);
  expect(parse("true")).toBe(true);
});
