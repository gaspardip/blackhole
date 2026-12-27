describe('cart', () => {
  it('adds the prices', () => {
    cy.addToCart('apple');
    cy.assertTotal(3);
  });

  it('shows an empty cart', () => {
    cy.get('#cart').expectEmpty();
  });

  it('keeps the cart', async () => {
    await globalThis.page.assertTotal(1);
  });
});
