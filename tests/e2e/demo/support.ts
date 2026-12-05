// Helpers of the demo end-to-end suites (feature 010).
import type { Page } from '@playwright/test';

/** The demo strip is one row whose actions are in a menu sheet on every screen (012 FR-020): open it (once). */
export async function openBar(page: Page) {
  const sheet = page.locator('dialog#demo-menu');
  if (!(await sheet.evaluate((d) => (d as HTMLDialogElement).open))) {
    await page.getByTestId('demo-menu-open').click();
  }
}
