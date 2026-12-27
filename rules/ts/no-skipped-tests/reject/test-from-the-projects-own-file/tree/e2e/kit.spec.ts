import {component, pw} from '.';

pw.test.skip('adds a price', async ({page}) => {
  await pw.expect(page.getByText('3')).toBeVisible();
});

component.skip('shows a price', async ({page}) => {
  await pw.expect(page.getByText('3')).toBeVisible();
});
