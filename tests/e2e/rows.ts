// The rows of the one data view (046): the ⋯ menu of a row and the confirmation it opens.
import { expect, type Locator } from '@playwright/test';

/** Opens a row's ⋯ menu and follows the action of that name. */
export async function rowAction(row: Locator, name: string | RegExp) {
  await row.locator('.dv-more').click();
  await row.page().locator(':popover-open').getByRole('link', { name }).click();
}

/** Follows a row's action that asks for confirmation, gives the reason when one is asked, and confirms. */
export async function confirmRow(row: Locator, name: string | RegExp, reason = '') {
  await rowAction(row, name);
  const dialog = row.page().locator('dialog[open]');
  await expect(dialog).toBeVisible();
  if (reason) {
    await expect(dialog.locator('textarea[name="reason"]')).toHaveAttribute('required', '');
    await dialog.locator('textarea[name="reason"]').fill(reason);
  }
  await dialog.locator('[data-confirm]').click();
}
