import assert from "node:assert/strict";
import { test } from "node:test";

test("net", () => assert.equal(net(), 1));
