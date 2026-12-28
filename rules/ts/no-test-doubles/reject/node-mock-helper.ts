import type { TestContext } from "node:test";
import * as rates from "./rates";

export function fixedRates(context: TestContext) {
  context.mock.method(rates, "rate", () => 2);
}

export function fixedFees({ mock: tracker }: TestContext) {
  tracker.method(rates, "fee", () => 0);
}
