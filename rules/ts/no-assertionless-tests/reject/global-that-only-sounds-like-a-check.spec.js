it('reads what it expects', () => {
  cy.expectedTotal();
});

test('runs a test that fails', () => {
  test.expectFailure('adds the prices', () => {
    cy.addToCart('apple');
  });
});

test('runs a suite that fails', () => {
  describe.expectFailure('prices', () => {
    cy.addToCart('apple');
  });
});
