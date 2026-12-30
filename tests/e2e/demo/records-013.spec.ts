import { mkdirSync } from 'node:fs';
import { randomUUID } from 'node:crypto';
import { join } from 'node:path';
import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';
import { needsDatabase } from '../auth/support';

needsDatabase(test.skip);

async function paired(page: Page) {
  for (const row of await page.locator('table[data-record-layout="state"] tbody tr').all()) {
    const cells = row.locator('td');
    if (await cells.count() < 2) continue;
    const a = await cells.nth(0).boundingBox();
    const b = await cells.nth(1).boundingBox();
    expect(a && b && a.y < b.y + b.height && b.y < a.y + a.height, await row.textContent()).toBeTruthy();
  }
  expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(2);
}

// The open page's badge requests (033 FR-016) must finish before the cookie changes role under it.
async function switchRole(page: Page, persona: string, lang: string) {
  await page.waitForLoadState('networkidle');
  await page.request.post('/demo/role', { form: { persona, lang }, headers: { 'sec-fetch-site': 'same-origin' } });
}

test('013 populated records, corrections, family release, RTL/LTR and screenshots', async ({ page }, info) => {
  test.setTimeout(120_000);
  const phone = info.project.name === 'demo-phone';
  const width = phone ? 390 : 1440;
  await page.setViewportSize({ width, height: phone ? 844 : 900 });
  const errors: string[] = [];
  page.on('pageerror', error => errors.push(error.message));
  page.on('console', message => { if (message.type() === 'error') errors.push(message.text()); });
  await page.goto('/');
  await page.getByTestId('persona-director').click();
  await expect(page).toHaveURL(/\/s\/demo-[0-9a-f]{8}\/director\/$/);
  const slug = new URL(page.url()).pathname.split('/')[2];
  const base = `/s/${slug}`;
  await switchRole(page, 'guardian', 'ar');
  await page.goto(`${base}/guardian/`);
  const childIds = await page.locator(`a[href^="${base}/guardian/child/"]`).evaluateAll(links =>
    links.map(link => link.getAttribute('href')!.split('/child/')[1].split('/')[0]),
  );
  expect(childIds.length).toBeGreaterThan(0);
  await switchRole(page, 'director', 'ar');
  const shotDir = process.env.MANBITNA_RECORD_SHOTS;
  async function shot(name: string) {
    await page.evaluate(() => document.fonts.ready);
    if (shotDir) {
      mkdirSync(shotDir, { recursive: true });
      await page.screenshot({ path: join(shotDir, `B-${name}-${width}.png`), scale: 'css' });
    }
  }

  const previous = new Date();
  previous.setDate(previous.getDate() - 7);
  const tomorrow = new Date();
  tomorrow.setDate(tomorrow.getDate() + 1);
  await page.goto(`${base}/director/registers/outstanding?from=${previous.toISOString().slice(0, 10)}&to=${tomorrow.toISOString().slice(0, 10)}`);
  const outstanding = await page.locator('tbody .dv-r a.dv-id').evaluateAll(links =>
    links.map(link => ({ href: link.getAttribute('href')!, group: link.textContent!.trim() })),
  );
  let draftRegister: { href: string; group: string; pupil: string } | undefined;
  for (const { href, group } of outstanding) {
    await page.goto(href);
    if (await page.getByTestId('register-state').getAttribute('data-register-state') !== 'untouched') continue;
    const roster = await page.locator('[data-student-id]').evaluateAll(rows =>
      rows.map(row => row.getAttribute('data-student-id')!),
    );
    const pupil = roster.find(id => childIds.includes(id));
    if (pupil) {
      draftRegister = { href, group, pupil };
      break;
    }
  }
  expect(draftRegister, 'an untouched register with a child linked to the guardian').toBeDefined();
  const { href: untouched, group: draftGroup, pupil: draftPupil } = draftRegister!;
  await expect(page.getByTestId('register-state')).toHaveAttribute('data-register-state', 'untouched');
  await expect(page.getByTestId('register-counts')).toHaveAttribute('data-provisional', 'true');
  await paired(page);
  await shot('not-started');
  const pupils = await page.locator('[data-student-row][data-student-id]').count();
  expect(pupils).toBeGreaterThan(0);
  expect(await page.locator('[data-count="absent"]').getAttribute('data-value')).toBe('0');
  const draftDate = await page.getByTestId('register-session-date').innerText();
  // Create the draft through the register sync route.
  const queueScope = await page.locator('[data-mb-register]').getAttribute('data-queue-scope');
  expect(queueScope).toBeTruthy();
  const draft = await page.request.post(`${untouched.split("?")[0]}/sync`, {
    headers: { 'sec-fetch-site': 'same-origin', 'X-Mb-Register-Scope': queueScope! },
    data: { batch_id: randomUUID(), ops: [{ op_id: randomUUID(), student_id: draftPupil, mark: 'late', marked_at: new Date().toISOString() }] },
  });
  expect(draft.status()).toBe(200);
  await page.goto(untouched);
  await expect(page.getByTestId('register-state')).toHaveAttribute('data-register-state', 'in_progress');
  await expect(page.locator('[data-count="late"]')).toHaveAttribute('data-value', '1');
  await expect(page.locator('[data-count="absent"]')).toHaveAttribute('data-value', '0');
  await paired(page);
  await shot('in-progress');

  // One day at a time, so each session comes with its date.
  const sessions: { id: string; date: string }[] = [];
  for (let back = 7; back >= 0; back--) {
    const day = new Date();
    day.setDate(day.getDate() - back);
    const date = day.toISOString().slice(0, 10);
    await page.goto(`${base}/director/office/sessions?from=${date}&from_to=${date}`);
    const ids = await page.getByTestId('session-row').evaluateAll(rows => rows.map(row => row.querySelector<HTMLInputElement>('input[name="id"]')!.value));
    sessions.push(...ids.map(id => ({ id, date })));
  }
  let sent = '';
  let sentDate = '';
  const submitted: string[] = [];
  for (const session of sessions) {
    const href = `${base}/director/sessions/${session.id}/register`;
    const response = await page.request.get(href);
    if (response.ok() && (await response.text()).includes('data-register-state="submitted"')) {
      if (!sent) [sent, sentDate] = [href, session.date];
      submitted.push(href.replace('/director/', '/teacher/'));
    }
  }
  expect(sent, 'the demo has submitted registers').not.toBe('');
  await page.goto(sent);
  await paired(page);
  await expect(page.getByTestId('register-submitter')).toBeVisible();
  const counts = await page.locator('[data-count]').evaluateAll(nodes => nodes.reduce((total, node) => total + Number(node.getAttribute('data-value')), 0));
  expect(counts).toBe(await page.getByTestId('row').count());
  await shot('sent');
  const opener = page.locator('a[href^="#correct-"]:visible').first();
  await opener.focus();
  await page.keyboard.press('Enter');
  const dialog = page.locator('dialog.sheet:visible');
  await expect(dialog).toHaveCount(1);
  const form = dialog.locator('form[action$="/corrections"]');
  const replacement = form.locator('select[name="to_mark"]');
  await expect(replacement).toHaveValue('');
  await form.locator('button[type="submit"]').click();
  await expect(replacement).toBeFocused();
  const oldMark = await form.locator('[name="from_mark"]').inputValue();
  await replacement.selectOption(oldMark === 'excused' ? 'present' : 'excused');
  await form.locator('button[type="submit"]').click();
  await expect(form.locator('[name="reason"]')).toBeFocused();
  await form.locator('[name="reason"]').fill('قدّمت الأسرة عذرًا مكتوبًا');
  await form.locator('button[type="submit"]').click();
  await expect(page.getByTestId('register-history')).toContainText('قدّمت الأسرة عذرًا مكتوبًا');
  await page.locator('a[href^="#correct-"]:visible').first().click();
  await page.keyboard.press('Escape');
  await expect(page.locator('dialog.sheet:visible')).toHaveCount(0);
  await expect(page.locator('a[href^="#correct-"]:visible').first()).toBeFocused();
  await paired(page);
  await shot('corrected');
  expect((await new AxeBuilder({ page }).include('main').analyze()).violations).toEqual([]);
  await page.getByTestId('register-history').scrollIntoViewIfNeeded();
  await shot('history');
  const pupilHref = await page.getByTestId('row').first().locator('a[href$="/attendance"]').getAttribute('href');
  await page.goto(pupilHref!);
  await expect(page.getByTestId('pupil-entry-row').first()).toBeVisible();
  await paired(page);
  await page.goto(pupilHref!.replace(/\/attendance$/, '/contact'));
  await expect(page.getByTestId('call-sheet-guardian').first()).toBeVisible();
  await paired(page);

  await page.goto(`${base}/director/absences`);
  await page.locator('tbody .dv-r a.dv-id').first().click();
  await expect(page.getByTestId('affected-sessions').locator('tbody .dv-r').first()).toBeVisible();
  await paired(page);
  await shot('affected');
  await page.goto(`${base}/director/absences?view=past`);
  await page.locator('tbody .dv-r a.dv-id').last().click();
  // 004 FR-041: with everything decided the page opens on the decided sessions; the other view says why it is empty.
  await expect(page.getByTestId('affected-sessions').locator('tbody .dv-r').first()).toBeVisible();
  await page.getByTestId('affected-sessions').locator('a[href*="view=todecide"]').click();
  await expect(page.getByTestId('affected-sessions')).toContainText('كل الحصص المتأثرة تم القرار بشأنها.');
  await page.getByTestId('affected-sessions').locator('a[href*="view=decided"]').click();
  await expect(page).toHaveURL(/view=decided/);
  await paired(page);
  await page.getByTestId('affected-sessions').locator('tbody .dv-r a.dv-id').first().click();
  await expect(page.getByTestId('cover-options')).toBeVisible();
  await page.locator('.app-page .page-header a.hdr-btn').first().click();
  // Only a decided class has a history.
  await page.locator('main .dv a[href*="view=decided"]').first().click();
  await expect(page).toHaveURL(/view=decided/);
  const coverRow = page.locator('tbody .dv-r').first();
  const historyHref = await coverRow.locator('a[href$="/history"]').getAttribute('href');
  const optionsHref = await coverRow.locator('a.dv-id').getAttribute('href');
  await paired(page);
  await page.goto(historyHref!);
  await expect(page.getByTestId('cover-history-row').first()).toBeVisible();
  await paired(page);
  await page.goto(optionsHref!);
  await expect(page.getByTestId('cover-options')).toBeVisible();
  expect(await page.locator('.att-chip,.att-list').count()).toBe(0);
  await page.goto(`${base}/director/attendance/absent?date=${sentDate}`);
  await expect(page.locator('tbody .dv-r').first()).toBeVisible();
  await paired(page);
  await page.goto(`${base}/director/inbox?view=sent`);
  await expect(page.getByTestId('inbox-notices')).toBeVisible();
  await paired(page);
  const noticeHref = await page.getByTestId('inbox-notices').locator('a[href*="/notices/"]').first().getAttribute('href');
  await page.goto(`${noticeHref}/recipients?view=all`);
  await expect(page.locator('.dv tbody tr').first()).toBeVisible();
  await paired(page);

  await switchRole(page, 'teacher', 'ar');
  await page.goto(`${base}/teacher/absences`);
  await paired(page);
  await page.getByTestId('my-absence-row').first().locator('a.dv-id').click();
  await paired(page);
  // The demo teacher opens only their own sessions, and which submitted register comes first changes with
  // the day the demo is built: take the first one that is this teacher's.
  let own = '';
  for (const href of submitted) {
    const response = await page.request.get(href);
    if (response.ok() && (await response.text()).includes('data-testid="roster-readonly"')) { own = href; break; }
  }
  expect(own, 'the demo teacher has a submitted register').not.toBe('');
  await page.goto(own);
  await expect(page.getByTestId('roster-readonly')).toBeVisible();
  await paired(page);

  await switchRole(page, 'guardian', 'ar');
  await page.goto(`${base}/guardian/child/${draftPupil}/attendance`);
  const familyRows = page.getByTestId('family-attendance-row');
  await expect(familyRows.first()).toBeVisible();
  await paired(page);
  await shot('family');
  // The demo uses one daily register per group. Another group may have a released mark that day.
  const draftEntry = familyRows
    .filter({ has: page.getByText(draftGroup, { exact: true }) })
    .filter({ has: page.getByText(draftDate, { exact: true }) });
  await expect(draftEntry).toHaveCount(0);
  expect((await new AxeBuilder({ page }).include('main').analyze()).violations).toEqual([]);

  await switchRole(page, 'director', 'fr');
  await page.goto(sent);
  await expect(page.locator('html')).toHaveAttribute('dir', 'ltr');
  await paired(page);
  await page.evaluate(() => {
    const root = document.documentElement;
    root.style.fontSize = `${parseFloat(getComputedStyle(root).fontSize) * 2}px`;
  });
  await paired(page);
  expect(errors).toEqual([]);
});

test('013 correction sheet opens and closes without JavaScript', async ({ browser, baseURL }, info) => {
  const context = await browser.newContext({ ...info.project.use, baseURL, javaScriptEnabled: false });
  const page = await context.newPage();
  await page.goto('/');
  await page.getByTestId('persona-director').click();
  await expect(page).toHaveURL(/\/s\/demo-[0-9a-f]{8}\/director\/$/);
  const base = new URL(page.url()).pathname.replace(/\/director\/$/, '');
  const sessions: string[] = [];
  for (let back = 7; back >= 0; back--) {
    const date = new Date(Date.now() - back * 86_400_000).toISOString().slice(0, 10);
    await page.goto(`${base}/director/office/sessions?from=${date}&from_to=${date}`);
    sessions.push(...await page.getByTestId('session-row').evaluateAll(rows => rows.map(row => row.querySelector<HTMLInputElement>('input[name="id"]')!.value)));
  }
  let sent = '';
  for (const session of sessions) {
    const href = `${base}/director/sessions/${session}/register`;
    const response = await page.request.get(href);
    if (response.ok() && (await response.text()).includes('data-register-state="submitted"')) { sent = href; break; }
  }
  expect(sent).not.toBe('');
  await page.goto(sent);
  await page.locator('a[href^="#correct-"]:visible').first().click();
  await expect(page.locator('dialog.sheet:visible')).toHaveCount(1);
  const form = page.locator('dialog.sheet:visible form[action$="/corrections"]');
  await expect(form.locator('select')).toHaveValue('');
  await form.locator('select').selectOption(await form.locator('[name="from_mark"]').inputValue() === 'excused' ? 'present' : 'excused');
  await form.locator('[name="reason"]').fill('تصحيح نموذج دون جافاسكربت');
  await form.locator('button[type="submit"]').click();
  await expect(page.getByTestId('register-history')).toContainText('تصحيح نموذج دون جافاسكربت');
  await page.locator('a[href^="#correct-"]:visible').first().click();
  await page.locator('dialog.sheet:visible [data-sheet-close]').click();
  await expect(page.locator('dialog.sheet:visible')).toHaveCount(0);
  await context.close();
});
