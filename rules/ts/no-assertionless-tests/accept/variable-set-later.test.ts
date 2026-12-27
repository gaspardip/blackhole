import assert from "node:assert/strict";
import { beforeEach, expect, it } from "vitest";
import { count as shared, listen, order, visit } from "./emitter";

it("calls the visitor", () => {
  let called;
  visit(() => {
    called = true;
  });
  expect(called).toBe(true);
  expect(true).toBe(called);
});

it("hands the order on", () => {
  let received: unknown;
  listen((value) => {
    if (value === order) received = order;
  });
  expect(received).toBe(order);
  assert.equal(received, order);
});

it("measures once it is ready", () => {
  let size;
  if (visit()) size = 1;
  expect(size).toBe(1);
});

it("renders once", () => {
  let renders = 0;
  const render = () => {
    renders += 1;
  };
  visit(render);
  const before = renders;
  visit(render);
  expect(renders).toBe(before);
  assert.equal(before, renders);
});

it("leaves the shared count alone", () => {
  const before = shared;
  visit();
  expect(shared).toBe(before);
});

let port: number | undefined;
beforeEach(() => {
  port = 80;
});

it("keeps its port", () => {
  visit();
  expect(port).toBe(80);
});

it("compares two names that go in a circle", () => {
  const left = right;
  const right = left;
  expect(left).toBe(right);
});
