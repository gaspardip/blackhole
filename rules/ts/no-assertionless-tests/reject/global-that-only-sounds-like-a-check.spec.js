it('reads what it expects', () => {
  cy.expectedTotal();
});

test('runs a test that fails', () => {
  test.expectFailure('adds the prices', () => {
    cy.addToCart('apple');
  });
});
