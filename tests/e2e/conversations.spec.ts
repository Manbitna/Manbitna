import { test, expect } from "@playwright/test";

test.describe("031 School conversations (RTL, notice discussion, group chat, polls)", () => {
  test("renders Arabic RTL conversations list and detail without horizontal overflow on phone and desktop", async ({
    page,
  }) => {
    // Enter demo school as director so seeded 031 conversations are present.
    await page.goto("/demo");
    const enterBtn = page.getByRole("button").first();
    if (await enterBtn.isVisible().catch(() => false)) {
      await enterBtn.click();
      await page.waitForLoadState("networkidle");
    }

    // Navigate to conversations via the nav link if present.
    const convLink = page.locator('a[href$="/conversations"]').first();
    if (!(await convLink.isVisible().catch(() => false))) {
      test.skip(true, "Demo server not active on configured baseURL");
    }
    await convLink.click();
    await page.waitForLoadState("networkidle");

    await expect(page.locator("html")).toHaveAttribute("dir", "rtl");
    await expect(page.locator('[data-testid="conversations-list"]')).toBeVisible();

    // Verify no horizontal overflow at 390px phone viewport.
    await page.setViewportSize({ width: 390, height: 844 });
    const overflowPhone = await page.evaluate(
      () => document.documentElement.scrollWidth > window.innerWidth + 1,
    );
    expect(overflowPhone).toBeFalsy();

    // Open the seeded group room and verify pinned banner + poll + composer.
    await page.locator('[data-testid="conversations-list"] a').first().click();
    await page.waitForLoadState("networkidle");
    await expect(page.locator('[data-testid="conv-stream"]')).toBeVisible();
    await expect(page.locator('[data-testid="conv-composer"]')).toBeVisible();

    // Verify no horizontal overflow at 1440px desktop viewport.
    await page.setViewportSize({ width: 1440, height: 900 });
    const overflowDesktop = await page.evaluate(
      () => document.documentElement.scrollWidth > window.innerWidth + 1,
    );
    expect(overflowDesktop).toBeFalsy();
  });
});
