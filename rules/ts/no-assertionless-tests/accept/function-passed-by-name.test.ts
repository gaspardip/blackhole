import { expect, it } from "vitest";
import { load, parse, rows } from "./parser";

const checkTotal = (total: number) => expect(total).toBe(1);

function checkRow(row: string) {
  expect(parse(row)).toBe(1);
}

const checks = { row: checkRow };

const ignore = () => undefined;

function inEveryRow(check: (row: string) => void) {
  for (const row of rows) check(row);
}

it("checks what a promise gives", () => load("1").then(checkTotal));

it("checks with the first of two functions", () =>
  load("1").then(checkTotal, ignore));

it("checks every row", () => {
  rows.forEach(checkRow);
});

it("checks with a function in an object", () => {
  rows.forEach(checks.row);
});

it("hands the check to a helper", () => {
  inEveryRow(checkRow);
});
