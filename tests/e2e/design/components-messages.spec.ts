// Visual and behaviour spec of the messages group (009 T052; part of T042).
import { test, expect } from '@playwright/test';
import { combos, open, noHorizontalOverflow } from './components-matrix';

for (const c of combos) {
  test(`messages ${c.typeface} ${c.theme} ${c.palette}`, async ({ page }) => {
    await open(page, 'messages', c);
    await noHorizontalOverflow(page);
    await expect(page).toHaveScreenshot(`messages-${c.typeface}-${c.theme}-${c.palette}.png`, { fullPage: true });
  });
}

test('the acknowledgement block offers two actions until acknowledged, then a check and no button', async ({ page }) => {
  await open(page, 'messages', combos[0]);
  const pending = page.locator('[data-demo="notice-unread"] .ack');
  await expect(pending.getByRole('button', { name: 'تأكيد الاطّلاع' })).toBeVisible();
  await expect(pending.getByRole('link', { name: 'ردّ خاص' })).toBeVisible();
  const done = page.locator('[data-demo="notice-acknowledged"] .ack');
  await expect(done).toContainText('اطّلعت في');
  await expect(done.locator('use')).toHaveAttribute('href', '#i-check');
  await expect(done.getByRole('button')).toHaveCount(0);
  await expect(page.locator('[data-demo="notice-plain"] .ack')).toHaveCount(0);
  await expect(page.locator('[data-demo="notice-corrected"] .notice-correction')).toContainText('عُدّل في');
});

test('notice list: unread dot, important flag with icon and word, class chips', async ({ page }) => {
  await open(page, 'messages', combos[0]);
  const items = page.locator('.notice-item');
  await expect(items).toHaveCount(3);
  await expect(page.locator('.notice-item[data-unread="true"]')).toHaveCount(2);
  const flag = items.first().locator('.chip[data-kind="late"]');
  await expect(flag).toContainText('مهم');
  await expect(flag.locator('svg')).toHaveCount(1);
});

test('each message follows its own direction; the composer is labelled and its send arrow mirrored', async ({ page }) => {
  await open(page, 'messages', combos[0]);
  const french = page.locator('.msg-text', { hasText: 'Merci beaucoup' });
  await expect(french).toHaveAttribute('dir', 'auto');
  await expect(page.getByLabel('نص الرد')).toBeVisible();
  const send = page.getByRole('button', { name: 'إرسال' }).locator('svg');
  expect(await send.evaluate((e) => getComputedStyle(e).transform)).toBe('matrix(-1, 0, 0, 1, 0, 0)');
  await expect(page.locator('.msg[data-own="true"]')).toHaveCount(2);
  await expect(page.getByRole('button', { name: /لم يُرسَل/ })).toBeVisible();
});
