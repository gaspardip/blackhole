const state = { ready: false };
it("values", () => {
  expect(first()).toBe(true);
  expect(state.ready);
});
