import test from "node:test";
import tspl from "@matteo.collina/tspl";
import { parse } from "./parser";

test("plans and checks nothing", (t) => {
  tspl(t, { plan: 1 });
  parse("1");
});
