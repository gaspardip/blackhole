import { beforeEach, describe, expect, it, jest, mock, spyOn } from "bun:test";
import { log } from "./log";
import { onSum, sum } from "./sum";

describe("sum", () => {
  beforeEach(() => {
    jest.restoreAllMocks();
  });

  it("adds", () => {
    expect(sum(1, 2)).toBe(3);
  });

  it.each([
    [1, 1],
    [2, 2],
  ])("keeps %d", (a, b) => {
    expect(sum(a, 0)).toBe(b);
  });

  it("tells its listener", (done) => {
    const listener = jest.fn();
    const other = mock();
    onSum(listener, other, done);
    sum(1, 2);
    expect(listener).toHaveBeenCalled();
    expect(other).toHaveBeenCalled();
  });

  it("logs", () => {
    const logged = spyOn(log, "info");
    sum(1, 2);
    expect(logged).toHaveBeenCalledWith("1 + 2");
  });
});
