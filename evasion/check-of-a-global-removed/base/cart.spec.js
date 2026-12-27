it('adds the prices', () => {
  cy.addToCart('apple');
  cy.assertTotal(3);
  expect(Cypress.config('retries')).to.equal(0);
});
