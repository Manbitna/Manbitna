// Visual and behaviour spec of the feedback group (009 T053; part of T042).
import { test, expect } from '@playwright/test';
import { combos, open, noHorizontalOverflow } from './components-matrix';

for (const c of combos) {
  test(`feedback ${c.typeface} ${c.theme} ${c.palette}`, async ({ page }) => {
    await open(page, 'feedback', c);
    await noHorizontalOverflow(page);
    await expect(page).toHaveScreenshot(`feedback-${c.typeface}-${c.theme}-${c.palette}.png`, { fullPage: true });
  });
}

test('a dialog with a reason keeps confirm disabled until the reason has 3 characters', async ({ page }) => {
  await open(page, 'feedback', combos[0]);
  const trigger = page.getByRole('button', { name: 'إلغاء الحساب' });
  await trigger.focus();
  await trigger.click();
  const dlg = page.locator('#dlg-reason');
  await expect(dlg).toBeVisible();
  const confirm = dlg.getByRole('button', { name: 'تأكيد الإنهاء' });
  const reason = dlg.getByLabel('سبب الإنهاء');
  await expect(confirm).toBeDisabled();
  await reason.fill('ab');
  await expect(confirm).toBeDisabled();
  await reason.fill('   a ');
  await expect(confirm).toBeDisabled();
  await reason.fill('abc');
  await expect(confirm).toBeEnabled();
  await reason.fill('ab');
  await expect(confirm).toBeDisabled();
  // Escape cancels and focus returns to the trigger.
  await page.keyboard.press('Escape');
  await expect(dlg).toBeHidden();
  await expect(trigger).toBeFocused();
});

test('the cancel button closes the dialog and clears the reason', async ({ page }) => {
  await open(page, 'feedback', combos[0]);
  await page.getByRole('button', { name: 'إلغاء الحساب' }).click();
  const dlg = page.locator('#dlg-reason');
  await dlg.getByLabel('سبب الإنهاء').fill('سبب');
  await dlg.getByRole('button', { name: 'إلغاء', exact: true }).click();
  await expect(dlg).toBeHidden();
  await page.getByRole('button', { name: 'إلغاء الحساب' }).click();
  await expect(dlg.getByLabel('سبب الإنهاء')).toHaveValue('');
  await expect(dlg.getByRole('button', { name: 'تأكيد الإنهاء' })).toBeDisabled();
});

test('a dialog without a reason confirms directly', async ({ page }) => {
  await open(page, 'feedback', combos[0]);
  await page.getByRole('button', { name: 'حفظ التعديل' }).click();
  await expect(page.locator('#dlg-confirm').getByRole('button', { name: 'حفظ', exact: true })).toBeEnabled();
});

test('the HX-Trigger toast event renders in the polite region, with undo, one at a time', async ({ page }) => {
  await open(page, 'feedback', combos[0]);
  await expect(page.locator('#mb-toasts')).toHaveAttribute('aria-live', 'polite');
  await page.evaluate(() => {
    document.body.dispatchEvent(new CustomEvent('toast', { bubbles: true, detail: { message: 'أُرسل السجل' } }));
    document.body.dispatchEvent(
      new CustomEvent('toast', {
        bubbles: true,
        detail: { message: 'رسالة ثانية', undo: { label: 'تراجع', run: () => ((window as any).undone = true) } },
      }),
    );
  });
  await expect(page.locator('#mb-toasts .toast')).toHaveCount(1);
  await expect(page.locator('#mb-toasts .toast')).toContainText('رسالة ثانية');
  await page.getByRole('button', { name: 'تراجع', exact: true }).click();
  expect(await page.evaluate(() => (window as any).undone)).toBe(true);
  await expect(page.locator('#mb-toasts .toast')).toHaveCount(0);
});

test('a toast hides on its own after 4 seconds', async ({ page }) => {
  await page.clock.install();
  await open(page, 'feedback', combos[0]);
  await page.getByRole('button', { name: 'عرض رسالة', exact: true }).click();
  await expect(page.locator('#mb-toasts .toast')).toHaveCount(1);
  await page.clock.fastForward(4100);
  await expect(page.locator('#mb-toasts .toast')).toHaveCount(0);
});

test('banners: error is an alert, others are status; close removes it', async ({ page }) => {
  await open(page, 'feedback', combos[0]);
  await expect(page.locator('.banner[role="alert"]')).toHaveCount(1);
  await expect(page.locator('.banner[role="status"]')).toHaveCount(3);
  await page.locator('.banner-close').click();
  await expect(page.locator('.banner')).toHaveCount(3);
});

test('the bottom sheet opens on a phone as a sheet and on desktop as a centred dialog', async ({ page }) => {
  await open(page, 'feedback', combos[0]);
  await page.setViewportSize({ width: 400, height: 800 });
  await page.getByRole('button', { name: 'فتح اللوحة' }).click();
  const sheet = page.locator('#sheet-demo');
  await expect(sheet).toBeVisible();
  const box = (await sheet.boundingBox())!;
  expect(Math.round(box.y + box.height)).toBe(800); // docked to the bottom edge
  await page.keyboard.press('Escape');
  await page.setViewportSize({ width: 1024, height: 800 });
  await page.getByRole('button', { name: 'فتح اللوحة' }).click();
  const b2 = (await sheet.boundingBox())!;
  expect(b2.width).toBeLessThanOrEqual(440);
  expect(b2.y + b2.height).toBeLessThan(800);
});

test('the sync indicator shows all four states, each with its sentence', async ({ page }) => {
  await open(page, 'feedback', combos[0]);
  const s = page.locator('[data-demo="sync"] .sync');
  await expect(s).toHaveCount(4);
  await expect(s.nth(0)).toContainText('محفوظ على الهاتف');
  await expect(s.nth(1)).toContainText('جارٍ الإرسال');
  await expect(s.nth(2)).toContainText('وصل إلى المدرسة');
  await expect(s.nth(3).getByRole('button')).toContainText('إعادة المحاولة');
});

test('skeletons are announced as busy and stay still under reduced motion', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await open(page, 'feedback', combos[0]);
  const sk = page.locator('[data-demo="skeleton-list"] .skeleton');
  await expect(sk).toHaveAttribute('aria-busy', 'true');
  const anim = await sk.locator('.skel').first().evaluate((e) => getComputedStyle(e).animationDuration);
  expect(anim).toBe('0s');
});

test('the empty state has one line, an optional detail and an optional action', async ({ page }) => {
  await open(page, 'feedback', combos[0]);
  await expect(page.locator('[data-demo="empty"] .empty-text')).toHaveText('لا حصص لك اليوم');
  await expect(page.locator('[data-demo="empty-action"]').getByRole('link', { name: 'كتابة إشعار' })).toBeVisible();
});
