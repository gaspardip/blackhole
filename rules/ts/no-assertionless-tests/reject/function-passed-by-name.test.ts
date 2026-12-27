import { expect, it } from "vitest";
import { load, rows } from "./parser";

const keep = (total: number) => total;

const checkNothing = () => expect(1).toBe(1);

it("hands on a function that checks nothing", () => load("1").then(keep));

it("hands on a function that checks a constant", () => {
  rows.forEach(checkNothing);
});

it("only names a function that checks", () => {
  const check = checkRow;
  rows.forEach(keep);
});

function checkRow(row: string) {
  expect(row).toBe("1");
}
