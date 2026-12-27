import { it } from "vitest";
import { add } from "./add";

it("takes two numbers", () => {
  const sum = add(1, 2);
  return sum;
});
