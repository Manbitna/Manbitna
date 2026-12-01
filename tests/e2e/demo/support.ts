// Helpers of the demo end-to-end suites (feature 010).
import type { Page } from '@playwright/test';

/** On a phone the demo bar's actions are in a menu: open it (once). A no-op on desktop. */
export async function openBar(page: Page) {
  const menu = page.locator('.demo-strip-menu');
  if ((await menu.isVisible()) && !(await menu.evaluate((d) => (d as HTMLDetailsElement).open))) {
    await menu.locator('summary').click();
  }
}
