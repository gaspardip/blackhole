import { expectTypeOf, it } from "vitest";

it("may miss the runner's variable", () => {
  expectTypeOf(process.env.VITEST).toEqualTypeOf<string | undefined>();
});
