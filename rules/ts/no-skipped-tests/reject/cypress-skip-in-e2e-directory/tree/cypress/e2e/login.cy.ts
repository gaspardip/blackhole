describe('login', () => {
	before(function () {
		this.skip();
	});

	it('shows the dashboard', function () {
		this.skip();
		cy.visit('/').contains('Dashboard');
	});
});
