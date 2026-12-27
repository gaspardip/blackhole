import { expectTypeOf, it } from "vitest";
import { add } from "./add";

it("takes two numbers", () => {
  expectTypeOf(add).parameters.toEqualTypeOf<[number, number]>();
});

it("gives a number", () => {
  expectTypeOf(add(1, 2)).toBeNumber();
});
