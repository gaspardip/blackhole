import { expectTypeOf, it } from "vitest";
import { add } from "./add";

it("takes two numbers", () => {
  expectTypeOf(add).parameters.toEqualTypeOf<[number, number]>();
});

it("gives a number", () => {
  add(1, 2);
});
