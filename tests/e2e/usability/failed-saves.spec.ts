// A failed write of an enhanced form keeps the form and says what happened (015 FR-002, T008).
//
// The person editor is the enhanced form the audit watched (the contact save of a person): htmx posts it from a
// dialog. A real validation failure comes back as a fragment with the message beside its field and focus on it
// (existing behaviour, kept). Anything else must not lose what was typed and must not guess: a refusal (4xx) says
// it was not saved; a 5xx, a lost connection or a timeout says it could not be confirmed, offers to check in
// another tab and to send again, and the script never replays the request on its own.
import { expect, test, type BrowserContext, type Page } from '@playwright/test';
import { DIRECTOR, needsDatabase, sessionCookies } from '../auth/support';

needsDatabase(test.skip);
test.setTimeout(120_000);

/** A person of this run, and the editor open on them with an email and a form of address typed. */
async function openEditor(context: BrowserContext, info: { project: { name: string } }) {
  const name = `شخص فشل ${Date.now()} ${info.project.name}`;
  const response = await context.request.post('/s/sidr/director/admin/people', {
    headers: { 'sec-fetch-site': 'same-origin' }, form: { name_ar: name }, maxRedirects: 0,
  });
  expect(response.status()).toBe(303);
  const page = await context.newPage();
  await page.goto('/s/sidr/director/admin/people?show=all&q=' + encodeURIComponent(name));
  await page.getByTestId('person-row').getByRole('link', { name: 'تعديل', exact: true }).click();
  const dialog = page.locator('#person-editor');
  await expect(dialog).toBeVisible();
  return { page, dialog, name };
}

const isSave = (method: string, url: string) => method === 'POST' && /\/admin\/people\/[0-9a-f-]{36}$/.test(new URL(url).pathname);

/** Counts the saves the page sends, and answers each as the test says ('hang' gives no answer within the page's wait). */
async function watchSaves(page: Page, answer: (n: number) => 'continue' | 'abort' | 'hang' | { status: number }) {
  const seen: number[] = [];
  await page.route((url) => /\/admin\/people\/[0-9a-f-]{36}$/.test(url.pathname), async (route) => {
    if (!isSave(route.request().method(), route.request().url())) return route.continue();
    seen.push(Date.now());
    const reply = answer(seen.length);
    if (reply === 'continue') return route.continue();
    if (reply === 'abort') return route.abort('connectionreset');
    if (reply === 'hang') {
      // By then the page has given up on its own; ending the request late is not part of what is under test.
      await new Promise((resolve) => setTimeout(resolve, 1500));
      return route.abort('timedout').catch(() => undefined);
    }
    return route.fulfill({ status: reply.status, contentType: 'text/plain', body: 'no' });
  });
  return seen;
}

/** The page waits 30 s for a save (the layout's htmx-config); a test shortens the wait, never the behaviour. */
const setSaveWait = (page: Page, ms: number) => page.evaluate((wait) => { (window as unknown as { htmx: { config: { timeout: number } } }).htmx.config.timeout = wait; }, ms);

test('a refused save says it was not saved, keeps what was typed and sends nothing again', async ({ browser, baseURL }, info) => {
  const context = await browser.newContext({ ...info.project.use, baseURL });
  await context.addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  const { page, dialog } = await openEditor(context, info);
  const saves = await watchSaves(page, () => ({ status: 403 }));

  await dialog.locator('[name="email"]').fill('refused@example.test');
  await dialog.locator('[name="form_of_address"]').selectOption('f');
  await dialog.getByRole('button', { name: 'حفظ التغييرات' }).click();

  const notice = dialog.locator('.form-failure');
  await expect(notice).toHaveCount(1);
  await expect(notice).toHaveAttribute('data-state', 'rejected');
  await expect(notice).toHaveAttribute('role', 'alert');
  await expect(notice).toBeFocused();
  // Only the words of its state are there to read (and to hear): the other message is not displayed.
  await expect(notice).toContainText('لم يُحفظ التعديل', { useInnerText: true });
  await expect(notice).not.toContainText('تعذّر التأكد', { useInnerText: true });
  await expect(notice.locator('p:visible')).toHaveCount(1);
  // Nothing to send again for a refusal: the way forward is the fields and the ordinary Save.
  await expect(notice.getByRole('button')).toHaveCount(0);
  await expect(notice.getByRole('link')).toHaveCount(0);
  // The notice sits by the action, inside the dialog, and what was typed stays.
  await expect(dialog.locator('.sheet-actions')).toBeVisible();
  expect(await notice.evaluate((el) => el.nextElementSibling?.classList.contains('sheet-actions'))).toBe(true);
  await expect(dialog.locator('[name="email"]')).toHaveValue('refused@example.test');
  await expect(dialog.locator('[name="form_of_address"]')).toHaveValue('f');
  await expect(dialog).toBeVisible();
  await page.waitForTimeout(1200);
  expect(saves.length, 'the save was sent once and never replayed').toBe(1);

  // Saving again is the person's own act, and a new answer replaces the notice instead of stacking a second.
  await dialog.getByRole('button', { name: 'حفظ التغييرات' }).click();
  await expect.poll(() => saves.length).toBe(2);
  await expect(dialog.locator('.form-failure')).toHaveCount(1);
  await context.close();
});

for (const [label, reply] of [
  ['a lost connection', 'abort'],
  ['a server error', { status: 502 }],
] as const) {
  test(`${label}: could not be confirmed, check first, send again only on a tap`, async ({ browser, baseURL }, info) => {
    const context = await browser.newContext({ ...info.project.use, baseURL });
    await context.addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
    const { page, dialog } = await openEditor(context, info);
    const saves = await watchSaves(page, (n) => (n === 1 ? reply : 'continue'));
    const email = `unconfirmed.${Date.now()}@example.test`;

    await dialog.locator('[name="email"]').fill(email);
    await dialog.getByRole('button', { name: 'حفظ التغييرات' }).click();

    const notice = dialog.locator('.form-failure');
    await expect(notice).toHaveCount(1);
    await expect(notice).toHaveAttribute('data-state', 'unconfirmed');
    await expect(notice).toContainText('تعذّر التأكد', { useInnerText: true });
    await expect(notice).not.toContainText('لم يُحفظ التعديل', { useInnerText: true });
    await expect(notice.locator('p:visible')).toHaveCount(1);
    // The entries are still there: the person neither retypes the address nor starts over.
    await expect(dialog.locator('[name="email"]')).toHaveValue(email);
    await expect(dialog).toBeVisible();

    // Check first: another tab on the page the write belongs to, so the form here is not lost.
    const check = notice.getByRole('link', { name: 'تحقّق مما حُفظ' });
    await expect(check).toHaveAttribute('target', '_blank');
    await expect(check).toHaveAttribute('href', page.url());
    await expect(check).toHaveAttribute('rel', /noopener/);

    // Nothing is replayed behind the person's back.
    await page.waitForTimeout(1500);
    expect(saves.length, 'the request was not sent again on its own').toBe(1);

    // An explicit tap sends it again, the notice goes, and the save goes through once.
    await notice.getByRole('button', { name: 'إعادة الإرسال' }).click();
    await expect(page).toHaveURL(/notice=contact-saved/);
    expect(saves.length, 'one more request, on the tap').toBe(2);
    await expect(page.locator('.form-failure')).toHaveCount(0);
    await expect(page.getByTestId('person-row')).toContainText(email);
    await context.close();
  });
}

test('no answer within the page\'s wait is also unconfirmed: the form stays, nothing is sent again until the tap', async ({ browser, baseURL }, info) => {
  const context = await browser.newContext({ ...info.project.use, baseURL });
  await context.addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  const { page, dialog } = await openEditor(context, info);
  const saves = await watchSaves(page, (n) => (n === 1 ? 'hang' : 'continue'));
  const email = `timeout.${Date.now()}@example.test`;
  await setSaveWait(page, 300);
  // Which way the page learned of the failure is part of the claim: htmx's own timeout, not a reset or an error status.
  await page.evaluate(() => {
    const seen: string[] = [];
    (window as unknown as { __htmxFailures: string[] }).__htmxFailures = seen;
    for (const name of ['htmx:timeout', 'htmx:sendError', 'htmx:responseError']) document.addEventListener(name, () => seen.push(name));
  });
  const failures = () => page.evaluate(() => (window as unknown as { __htmxFailures: string[] }).__htmxFailures);

  await dialog.locator('[name="email"]').fill(email);
  await dialog.getByRole('button', { name: 'حفظ التغييرات' }).click();

  const notice = dialog.locator('.form-failure');
  await expect(notice).toHaveCount(1);
  await expect(notice).toHaveAttribute('data-state', 'unconfirmed');
  await expect(notice).toBeFocused();
  await expect(notice).toContainText('تعذّر التأكد', { useInnerText: true });
  await expect(notice).not.toContainText('لم يُحفظ التعديل', { useInnerText: true });
  await expect(dialog.locator('[name="email"]')).toHaveValue(email);
  await expect(dialog).toBeVisible();
  expect(await failures()).toEqual(['htmx:timeout']);

  // The request is over for the page, and nothing starts another one behind the person's back.
  await page.waitForTimeout(1800);
  expect(saves.length, 'the request was not sent again on its own').toBe(1);
  expect(await failures(), 'the late end of the held request is not a second failure').toEqual(['htmx:timeout']);
  await expect(dialog.locator('.form-failure')).toHaveCount(1);

  // The ordinary wait is back before the tap, so the second request is judged as any save is.
  await setSaveWait(page, 30_000);
  await notice.getByRole('button', { name: 'إعادة الإرسال' }).click();
  await expect(page).toHaveURL(/notice=contact-saved/);
  expect(saves.length, 'one more request, on the tap').toBe(2);
  await expect(page.getByTestId('person-row')).toContainText(email);
  await context.close();
});

test('a stale failure notice is replaced by the real validation message of the next try', async ({ browser, baseURL }, info) => {
  const context = await browser.newContext({ ...info.project.use, baseURL });
  await context.addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  const { page, dialog } = await openEditor(context, info);
  await watchSaves(page, (n) => (n === 1 ? 'abort' : 'continue'));

  await dialog.locator('[name="email"]').fill('broken');
  await dialog.getByRole('button', { name: 'حفظ التغييرات' }).click();
  await expect(dialog.locator('.form-failure')).toHaveAttribute('data-state', 'unconfirmed');

  // The second try reaches the school, which says what is wrong with the address: beside its field, focused.
  await dialog.getByRole('button', { name: 'إعادة الإرسال' }).click();
  await expect(dialog.locator('.form-failure')).toHaveCount(0);
  await expect(dialog).toContainText('أدخل بريدًا إلكترونيًا صحيحًا');
  await expect(dialog.locator('[name="email"]')).toHaveValue('broken');
  await expect(dialog.locator('[name="email"]')).toBeFocused();
  await expect(dialog.locator('[name="email"]')).toHaveAttribute('aria-invalid', 'true');
  await context.close();
});

test('the failure words are in the page for every language, from the catalogue', async ({ browser, baseURL }, info) => {
  const context = await browser.newContext({ ...info.project.use, baseURL });
  await context.addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  const page = await context.newPage();
  await page.goto('/s/sidr/director/admin/people');
  const template = page.locator('template#form-failure');
  await expect(template).toHaveCount(1);
  const text = await template.evaluate((t: HTMLTemplateElement) => t.content.textContent!.replace(/\s+/g, ' ').trim());
  expect(text).toContain('لم يُحفظ التعديل');
  expect(text).toContain('تعذّر التأكد');
  expect(text).toContain('تحقّق مما حُفظ');
  expect(text).toContain('إعادة الإرسال');
  await context.close();
});
