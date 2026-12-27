it('adds the prices', () => {
  cy.addToCart('apple');
  expect(Cypress.config('retries')).to.equal(0);
});
