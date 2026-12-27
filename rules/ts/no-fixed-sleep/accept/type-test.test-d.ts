import { expectTypeOf, it } from "vitest";
import { later } from "./later";

it("takes what setTimeout takes", () => {
  expectTypeOf(later).toEqualTypeOf(setTimeout);
});
