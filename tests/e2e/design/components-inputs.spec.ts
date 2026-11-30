// Visual and behaviour checks for #4-#8 and #40 (009 T042, inputs group).
import { test, expect } from '@playwright/test';
import { looks, open, shot, noHorizontalOverflow } from './matrix-forms';

const PATH = '/design/components/inputs';

for (const look of looks) {
  test(`inputs page ${look.typeface} ${look.theme} ${look.palette}`, async ({ page }) => {
    await open(page, PATH, look);
    await noHorizontalOverflow(page);
    await expect(page).toHaveScreenshot(shot('inputs', look), { fullPage: true, animations: 'disabled' });
  });
}

test('the code input accepts Arabic-Indic digits and stores ASCII', async ({ page }) => {
  await page.goto(PATH);
  const code = page.locator('#c_rest');
  await code.click();
  await code.pressSequentially('١٢٣٤٥٦');
  await expect(code).toHaveValue('123456');
});

test('the code input takes a paste, drops non-digits and keeps six', async ({ page, context }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write']).catch(() => {});
  await page.goto(PATH);
  const code = page.locator('#c_rest');
  await code.focus();
  await page.evaluate(() => {
    const dt = new DataTransfer();
    dt.setData('text', '٩٨ ٧٦-٥٤٣٢١');
    document.activeElement!.dispatchEvent(new ClipboardEvent('paste', { clipboardData: dt, bubbles: true, cancelable: true }));
  });
  await expect(code).toHaveValue('987654');
});

test('the code boxes are laid out left to right and the digits sit in them', async ({ page }) => {
  await page.goto(PATH);
  await expect(page.locator('#c_rest').locator('xpath=..')).toHaveCSS('direction', 'ltr');
  const code = page.locator('#c_rest');
  await code.click();
  await code.pressSequentially('12');
  const boxes = page.locator('#c_rest ~ .code-box');
  const first = (await boxes.nth(0).boundingBox())!;
  const second = (await boxes.nth(1).boundingBox())!;
  expect(first.x).toBeLessThan(second.x); // box 1 is at the left
  // The current box (third) is the highlighted one.
  await expect(boxes.nth(2)).toHaveCSS('border-top-width', '2px');
  await expect(boxes.nth(0)).toHaveCSS('border-top-width', '1px');
});

test('a locked code field is disabled', async ({ page }) => {
  await page.goto(PATH);
  await expect(page.locator('#c_lock')).toBeDisabled();
});

test('an email field reads left to right inside Arabic text', async ({ page }) => {
  await page.goto(PATH);
  const mail = page.locator('#f_mail');
  await expect(mail).toHaveCSS('direction', 'ltr');
  await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
  await expect(page.locator('#f_phone')).toHaveCSS('direction', 'ltr');
  const text = page.locator('p:has(bdi.ltr:text("ahmed.benali@example.com"))').first();
  await expect(text.locator('bdi.ltr').first()).toHaveCSS('direction', 'ltr');
});

test('a number field converts Arabic-Indic digits to ASCII', async ({ page }) => {
  await page.goto(PATH);
  const n = page.locator('#f_num');
  await n.fill('');
  await n.pressSequentially('٤٥٦');
  await expect(n).toHaveValue('456');
});

test('labels, help and errors are linked to their fields', async ({ page }) => {
  await page.goto(PATH);
  await expect(page.getByLabel('اسم الطالب', { exact: true }).first()).toBeVisible();
  const err = page.locator('#f_err');
  await expect(err).toHaveAttribute('aria-invalid', 'true');
  await expect(err).toHaveAttribute('aria-describedby', 'f_err-error');
  await expect(page.locator('#f_err-error')).toContainText('أدخل اسم الطالب');
});

test('a text area shows its counter from 80% of the limit', async ({ page }) => {
  await page.goto(PATH);
  await expect(page.locator('[data-count="t_reply"]')).toBeHidden();
  await expect(page.locator('[data-count="t_count"]')).toBeVisible();
  await page.locator('#t_reply').fill('x'.repeat(170));
  await expect(page.locator('[data-count="t_reply"]')).toBeVisible();
});

test('the search clear button appears and empties the field', async ({ page }) => {
  await page.goto(PATH);
  const clear = page.locator('.search-clear[data-clear="s_val"]');
  await expect(clear).toBeVisible();
  await clear.click();
  await expect(page.locator('#s_val')).toHaveValue('');
  await expect(clear).toBeHidden();
});

test('fields are 44 px high', async ({ page }) => {
  await page.goto(PATH);
  for (const id of ['#f_name', '#sel_rest', '#s_rest']) {
    const box = (await page.locator(id).boundingBox())!;
    expect(box.height).toBeGreaterThanOrEqual(44);
  }
});

test('the time field is a native 5-minute time input, left to right', async ({ page }) => {
  await page.goto(PATH);
  const t = page.locator('#f_time');
  await expect(t).toHaveAttribute('type', 'time');
  await expect(t).toHaveAttribute('step', '300');
  await expect(t).toHaveCSS('direction', 'ltr');
  await expect(t).toHaveValue('08:30');
  expect((await t.boundingBox())!.height).toBeGreaterThanOrEqual(44);
});

// File picker (#41, T086).
const csv = { name: 'students-2026.csv', mimeType: 'text/csv', buffer: Buffer.from('name,class\nأمين,3\n') };

test('the file picker is a real file input with two labels and a 44 px button', async ({ page }) => {
  await page.goto(PATH);
  const input = page.locator('#fp_rest');
  await expect(input).toHaveAttribute('type', 'file');
  await expect(page.locator('label[for="fp_rest"]')).toHaveCount(2); // the field label and the button
  const button = page.locator('label.btn[for="fp_rest"]');
  await expect(button).toContainText('اختيار ملف');
  expect((await button.boundingBox())!.height).toBeGreaterThanOrEqual(44);
  // The button is the click target of the hidden input, and the keyboard reaches the input.
  await input.focus();
  await expect(input).toBeFocused();
});

test('a chosen file shows its name and size as left-to-right isolates', async ({ page }) => {
  await page.goto(PATH);
  const field = page.locator('.filepick:has(#fp_rest)');
  await expect(field).toHaveAttribute('data-state', 'rest');
  await expect(field.locator('.filepick-name')).toContainText('لم يُختر أي ملف');
  await page.locator('#fp_rest').setInputFiles(csv);
  await expect(field).toHaveAttribute('data-state', 'chosen');
  const name = field.locator('.filepick-file');
  await expect(name).toHaveText('students-2026.csv');
  await expect(name).toHaveCSS('direction', 'ltr');
  await expect(field.locator('.filepick-size')).toHaveCSS('direction', 'ltr');
  await expect(field.locator('.filepick-size')).not.toBeEmpty();
  await expect(page.locator('#fp_rest-error')).toBeHidden();
  await expect(page.locator('#fp_rest')).not.toHaveAttribute('aria-invalid', 'true');
});

test('a wrong type is refused before upload with the page message', async ({ page }) => {
  await page.goto(PATH);
  const field = page.locator('.filepick:has(#fp_rest)');
  await page.locator('#fp_rest').setInputFiles({ name: 'logo.png', mimeType: 'image/png', buffer: Buffer.from('x') });
  await expect(field).toHaveAttribute('data-state', 'error');
  await expect(page.locator('#fp_rest-error')).toBeVisible();
  await expect(page.locator('#fp_rest-error')).toContainText('نوع الملف غير مدعوم');
  await expect(page.locator('#fp_rest')).toHaveAttribute('aria-invalid', 'true');
  await expect(page.locator('#fp_rest')).toHaveAttribute('aria-describedby', 'fp_rest-help fp_rest-error');
  expect(await page.locator('#fp_rest').evaluate((el: HTMLInputElement) => el.files!.length)).toBe(0); // nothing to upload
  await expect(field.locator('.filepick-name')).toContainText('لم يُختر أي ملف');
});

test('a file over the limit is refused, and a valid one clears the error', async ({ page }) => {
  await page.goto(PATH);
  const field = page.locator('.filepick:has(#fp_rest)');
  await page.locator('#fp_rest').setInputFiles({ name: 'big.csv', mimeType: 'text/csv', buffer: Buffer.alloc(2 * 1024 * 1024 + 1024) });
  await expect(field).toHaveAttribute('data-state', 'error');
  await expect(page.locator('#fp_rest-error')).toContainText('أكبر من 2 ميغابايت');
  expect(await page.locator('#fp_rest').evaluate((el: HTMLInputElement) => el.files!.length)).toBe(0);
  await page.locator('#fp_rest').setInputFiles(csv);
  await expect(field).toHaveAttribute('data-state', 'chosen');
  await expect(page.locator('#fp_rest-error')).toBeHidden();
  await expect(page.locator('#fp_rest')).toHaveAttribute('aria-describedby', 'fp_rest-help');
});

test('the file picker states render: server error, chosen and disabled', async ({ page }) => {
  await page.goto(PATH);
  await expect(page.locator('.filepick:has(#fp_err)')).toHaveAttribute('data-state', 'error');
  await expect(page.locator('#fp_err-error')).toBeVisible();
  await expect(page.locator('.filepick:has(#fp_chosen) .filepick-file')).toHaveText('students-2026-term1.csv');
  await expect(page.locator('#fp_dis')).toBeDisabled();
  await expect(page.locator('label.btn[for="fp_dis"]')).toHaveAttribute('aria-disabled', 'true');
});
