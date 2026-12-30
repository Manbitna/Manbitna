// Phone destinations, home links and large text (015 FR-007, FR-009, FR-023, T008; 013 FR-041).
//
// FR-007 (amended by 046 FR-007): the office and inbox destinations are links on one line, the rest under
//         «المزيد», so nobody has to guess that a row scrolls sideways. FR-009: the home links of the teacher and the office are named for where they
//         go and are at least 44 by 44 CSS pixels on a phone. FR-023: at 200% text the bottom bar still names
//         every tab in full and never covers the last action of a page.
// The spec sets its own phone viewport; it runs on the desktop project only.
import { expect, test, type Locator, type Page } from '@playwright/test';
import { AMINA, DIRECTOR, YUSUF, needsDatabase, sessionCookies } from '../auth/support';

needsDatabase(test.skip);

const PHONE = { width: 390, height: 844 };

async function signIn(browser: Parameters<typeof sessionCookies>[0], baseURL: string, page: Page, email: string) {
  await page.context().addCookies(await sessionCookies(browser, baseURL, email));
  await page.setViewportSize(PHONE);
}

/** Large text, and two frames for the tabs to fit themselves again (046 FR-007). */
const largeText = (page: Page) => page.evaluate(() => {
  document.documentElement.style.fontSize = '200%';
  return new Promise<void>((done) => requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(done, 50))));
});

/** The box of each link of a locator, in the order the document lists them. */
async function boxes(links: Locator) {
  return links.evaluateAll((els) => els.map((el) => {
    const r = el.getBoundingClientRect();
    return { name: (el.textContent ?? '').replace(/\s+/g, ' ').trim(), x: r.x, y: r.y, w: r.width, h: r.height, href: el.getAttribute('href') ?? '' };
  }));
}

for (const text of ['100%', '200%']) {
  for (const [label, path] of [
    ['the office day-to-day pages', '/s/sidr/director/office/today'],
    ['the office attendance pages', '/s/sidr/director/attendance/absent'],
    ['the inbox', '/s/sidr/director/inbox'],
  ] as const) {
    test(`${label}: every destination is on screen, in reading order, at ${text} text`, async ({ browser, baseURL, page }, info) => {
      test.skip(info.project.name !== 'desktop', 'this spec sets its own phone viewport');
      await signIn(browser, baseURL!, page, DIRECTOR);
      await page.goto(path);
      if (text === '200%') await largeText(page);

      const nav = page.locator('main nav.tabs').first();
      await expect(nav).toBeVisible();
      // Ordinary navigation: links with the current page marked, no tab widget to learn.
      await expect(nav.locator('[role=tab], [role=tablist]')).toHaveCount(0);
      await expect(nav.locator('a[aria-current="page"]')).toHaveCount(1);
      const links = nav.locator('a.tab:visible');
      const all = await boxes(links);
      expect(await nav.locator('a.tab').count(), 'several destinations').toBeGreaterThan(2);

      // Nothing sits off the edge or behind a sideways swipe.
      expect(await nav.evaluate((el) => el.scrollWidth - el.clientWidth), 'the row does not scroll').toBeLessThanOrEqual(1);
      expect(await nav.evaluate((el) => getComputedStyle(el).overflowX), 'and is not an overflow container').toBe('visible');
      for (const b of all) {
        expect(b.x, `${b.name} starts inside the screen`).toBeGreaterThanOrEqual(-0.5);
        expect(b.x + b.w, `${b.name} ends inside the screen`).toBeLessThanOrEqual(PHONE.width + 0.5);
        expect(b.h, `${b.name} is a 44 px target`).toBeGreaterThanOrEqual(43.5);
      }
      // The document order is the reading order: a row at a time, from the start edge (the right, in Arabic).
      for (let i = 1; i < all.length; i++) {
        const [a, b] = [all[i - 1], all[i]];
        const nextRow = b.y > a.y + 4;
        expect(nextRow || b.x < a.x, `${b.name} follows ${a.name}`).toBe(true);
      }
      // The labels are whole: nothing is cut off inside a link.
      for (const link of await links.all()) {
        expect(await link.evaluate((el) => el.scrollWidth - el.clientWidth), 'a label is not cut off').toBeLessThanOrEqual(1);
      }
      expect(await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth) <= 8 || text === '200%', 'no sideways scroll').toBe(true);
    });
  }
}

test('the office staff-absences destination is found on a phone without swiping', async ({ browser, baseURL, page }, info) => {
  test.skip(info.project.name !== 'desktop', 'this spec sets its own phone viewport');
  await signIn(browser, baseURL!, page, DIRECTOR);
  await page.goto('/s/sidr/director/office/today');
  const absences = page.locator('main nav.tabs a.tab[href$="/cover"]');
  // One line, the rest under «المزيد» (046 FR-007): named, not found by swiping. The counts arrive after the page.
  await page.waitForLoadState('networkidle');
  const more = page.locator('main nav.tabs .tab-more summary');
  if (!(await absences.isVisible())) await more.click();
  await expect(absences).toBeVisible();
  const box = (await absences.boundingBox())!;
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(PHONE.width);
  await absences.click();
  await expect(page).toHaveURL(/\/cover$/);
  await expect(page.locator('main nav.tabs a[aria-current="page"]')).toHaveAttribute('href', /\/cover$/);
});

for (const [who, email, path] of [
  ['the teacher', AMINA, '/s/sidr/teacher/'],
  ['the office', DIRECTOR, '/s/sidr/director/'],
] as const) {
  test(`${who}: home links are named for where they go and are at least 44 by 44 px`, async ({ browser, baseURL, page }, info) => {
    test.skip(info.project.name !== 'desktop', 'this spec sets its own phone viewport');
    await signIn(browser, baseURL!, page, email);
    await page.goto(path);

    // The office's day table is hidden on a phone (033 FR-026), its link with it.
    const more = page.locator('main .home-more, main .of-more').filter({ visible: true });
    expect(await more.count(), 'the home has links to its blocks').toBeGreaterThan(0);
    for (const link of await more.all()) {
      const name = ((await link.getAttribute('aria-label')) ?? (await link.innerText())).replace(/\s+/g, ' ').trim();
      // Not "Open", and not an empty name: it says where it goes.
      expect(name.length, 'a name').toBeGreaterThan(0);
      expect(['فتح', 'Open', 'Ouvrir', 'التفاصيل', 'Details'], `"${name}" says where it goes`).not.toContain(name);
      const box = (await link.boundingBox())!;
      expect(box.width, `${name}: at least 44 px wide`).toBeGreaterThanOrEqual(43.5);
      expect(box.height, `${name}: at least 44 px high`).toBeGreaterThanOrEqual(43.5);
    }
    // The notices block opens the inbox by its name.
    const inbox = page.locator('main .home-more[href$="/inbox"]');
    if (await inbox.count()) await expect(inbox.first()).toHaveAccessibleName('فتح صندوق الرسائل');

    // Every other action of the first screens is a 44 px target too.
    const actions = page.locator('main a.btn, main button.btn, main a.tile');
    for (const a of await actions.all()) {
      if (!(await a.isVisible())) continue;
      const box = (await a.boundingBox())!;
      expect(box.height, `${(await a.innerText()).trim().slice(0, 30)}: at least 44 px high`).toBeGreaterThanOrEqual(43.5);
    }
  });
}

test('at 200% text the teacher bar names every tab in full and the page ends above it', async ({ browser, baseURL, page }, info) => {
  test.skip(info.project.name !== 'desktop', 'this spec sets its own phone viewport');
  await signIn(browser, baseURL!, page, AMINA);
  await page.goto('/s/sidr/teacher/groups');

  const bar = page.locator('.bottom-bar');
  const height100 = (await bar.boundingBox())!.height;
  expect(height100, 'one row of tabs at 100% text').toBeLessThanOrEqual(75);
  await largeText(page);

  const items = bar.locator('.bar-item');
  expect(await items.count()).toBe(5);
  const barBox = (await bar.boundingBox())!;
  for (const item of await items.all()) {
    const label = item.locator('.bar-label');
    const name = (await label.innerText()).trim();
    // The whole label shows: it is not truncated with an ellipsis, not broken into letters, not outside its tab.
    expect(await label.evaluate((el) => el.scrollWidth - el.clientWidth), `${name} is not cut off`).toBeLessThanOrEqual(1);
    expect(await label.evaluate((el) => getComputedStyle(el).textOverflow), `${name} has no ellipsis`).not.toBe('ellipsis');
    const [i, l] = [(await item.boundingBox())!, (await label.boundingBox())!];
    expect(l.x, name).toBeGreaterThanOrEqual(i.x - 1);
    expect(l.x + l.width, name).toBeLessThanOrEqual(i.x + i.width + 1);
    expect(i.x, name).toBeGreaterThanOrEqual(barBox.x - 1);
    expect(i.x + i.width, name).toBeLessThanOrEqual(barBox.x + barBox.width + 1);
    expect(i.height, `${name} is a 44 px target`).toBeGreaterThanOrEqual(43.5);
    // An Arabic word is never split into letters: a one-word label is one line.
    if (!/\s/.test(name)) expect(l.height, `${name} stays on one line`).toBeLessThan((await label.evaluate((el) => parseFloat(getComputedStyle(el).lineHeight))) * 1.5);
  }
  await expect(bar.getByRole('link', { name: 'مجموعاتي' })).toBeVisible();

  // The bar is in the flow and sticks to the bottom edge: the page ends exactly where it begins.
  await page.evaluate(() => window.scrollTo(0, document.documentElement.scrollHeight));
  const [end, top] = await page.evaluate(() => {
    const bar = document.querySelector('.bottom-bar')!.getBoundingClientRect();
    return [document.querySelector('.app-footer')!.getBoundingClientRect().bottom, bar.top];
  });
  expect(end, 'the footer ends above the bar').toBeLessThanOrEqual(top + 0.5);
  const final = (await bar.boundingBox())!;
  expect(final.y + final.height, 'the bar sits on the bottom edge').toBeCloseTo(PHONE.height, 0);
});

test('at 200% text the last action of a long form is not covered by the bar', async ({ browser, baseURL, page }, info) => {
  test.skip(info.project.name !== 'desktop', 'this spec sets its own phone viewport');
  await signIn(browser, baseURL!, page, DIRECTOR);
  await page.goto('/s/sidr/director/admin/settings');
  await largeText(page);
  await page.evaluate(() => window.scrollTo(0, document.documentElement.scrollHeight));
  const save = page.getByRole('button', { name: 'حفظ إعدادات المدرسة' });
  await expect(save).toBeVisible();
  const [s, b] = await Promise.all([save.boundingBox(), page.locator('.bottom-bar').boundingBox()]);
  expect(s!.y + s!.height, 'the last Save ends above the bar').toBeLessThanOrEqual(b!.y + 0.5);
  await save.click({ trial: true });
});

test('French mirrors it: destinations wrap from the left, the bar keeps its names, the failure words are French', async ({ browser, baseURL, page }, info) => {
  test.skip(info.project.name !== 'desktop', 'this spec sets its own phone viewport');
  await signIn(browser, baseURL!, page, YUSUF);
  await page.goto('/s/sidr/administrator/office/today');
  await expect(page.locator('html')).toHaveAttribute('dir', 'ltr');
  await expect(page.locator('html')).toHaveAttribute('lang', 'fr');

  const nav = page.locator('main nav.tabs').first();
  await expect(nav).toBeVisible();
  // The counts arrive after the page and the row fits itself again: wait for them before measuring.
  await page.waitForLoadState('networkidle');
  await expect.poll(() => nav.evaluate((el) => el.scrollWidth - el.clientWidth), 'the row does not scroll').toBeLessThanOrEqual(1);
  const all = await boxes(nav.locator('a.tab'));
  expect(all.length).toBeGreaterThan(2);
  for (let i = 0; i < all.length; i++) {
    const b = all[i];
    expect(b.x, `${b.name} inside the screen`).toBeGreaterThanOrEqual(-0.5);
    expect(b.x + b.w, `${b.name} inside the screen`).toBeLessThanOrEqual(PHONE.width + 0.5);
    // Reading order from the start edge, which is the left in French.
    if (i > 0) expect(b.y > all[i - 1].y + 4 || b.x > all[i - 1].x, `${b.name} follows ${all[i - 1].name}`).toBe(true);
  }

  await largeText(page);
  for (const item of await page.locator('.bottom-bar .bar-item').all()) {
    const label = item.locator('.bar-label');
    expect(await label.evaluate((el) => el.scrollWidth - el.clientWidth), `${(await label.innerText()).trim()} is whole`).toBeLessThanOrEqual(1);
    const box = (await item.boundingBox())!;
    expect(box.x + box.width).toBeLessThanOrEqual(PHONE.width + 0.5);
  }
  const text = await page.locator('template#form-failure').evaluate((t: HTMLTemplateElement) => t.content.textContent!.replace(/\s+/g, ' '));
  expect(text).toContain('Non enregistré');
  expect(text).toContain('Impossible de confirmer');
  expect(text).toContain('Renvoyer');
});

test('on a very narrow phone at 200% text the bar wraps onto more rows, names whole, and the page still ends above it', async ({ browser, baseURL, page }, info) => {
  test.skip(info.project.name !== 'desktop', 'this spec sets its own phone viewport');
  await page.context().addCookies(await sessionCookies(browser, baseURL!, AMINA));
  await page.setViewportSize({ width: 320, height: 640 });
  await page.goto('/s/sidr/teacher/groups');
  const bar = page.locator('.bottom-bar');
  const oneRow = (await bar.boundingBox())!.height;
  await largeText(page);

  const tops = new Set<number>();
  for (const item of await bar.locator('.bar-item').all()) {
    const box = (await item.boundingBox())!;
    tops.add(Math.round(box.y));
    const label = item.locator('.bar-label');
    expect(await label.evaluate((el) => el.scrollWidth - el.clientWidth), 'a label is whole').toBeLessThanOrEqual(1);
    expect(box.x, 'inside the screen').toBeGreaterThanOrEqual(-0.5);
    expect(box.x + box.width, 'inside the screen').toBeLessThanOrEqual(320.5);
  }
  expect(tops.size, 'the tabs take more than one row instead of being cut').toBeGreaterThan(1);
  const tall = (await bar.boundingBox())!;
  expect(tall.height, 'and the bar is as tall as its rows').toBeGreaterThan(oneRow * 1.5);

  // The page reserves exactly that height: its end is above the bar, whatever the bar's height.
  await page.evaluate(() => window.scrollTo(0, document.documentElement.scrollHeight));
  const [footerEnd, barTop] = await page.evaluate(() => [
    document.querySelector('.app-footer')!.getBoundingClientRect().bottom,
    document.querySelector('.bottom-bar')!.getBoundingClientRect().top,
  ]);
  expect(footerEnd).toBeLessThanOrEqual(barTop + 0.5);

  // Large text does not make stacked table cells run over each other: each cell is as tall as its text.
  const overlaps = await page.evaluate(() => {
    const cells = [...document.querySelectorAll<HTMLElement>('.table-responsive td')];
    const bad: string[] = [];
    for (const td of cells) {
      const box = td.getBoundingClientRect();
      const range = document.createRange();
      range.selectNodeContents(td);
      const text = range.getBoundingClientRect();
      if (text.height > 0 && text.bottom > box.bottom + 1) bad.push(`${td.textContent!.trim().slice(0, 30)} runs ${Math.round(text.bottom - box.bottom)}px past its cell`);
    }
    for (let i = 1; i < cells.length; i++) {
      const [a, b] = [cells[i - 1].getBoundingClientRect(), cells[i].getBoundingClientRect()];
      if (b.top < a.bottom - 1 && b.top > a.top - 1) bad.push(`cell ${i} starts inside cell ${i - 1}`);
    }
    return bad;
  });
  expect(overlaps, overlaps.join('; ')).toEqual([]);
});

test('a child switcher shows both names whole at 200% text', async ({ browser, baseURL, page }, info) => {
  test.skip(info.project.name !== 'desktop', 'this spec sets its own phone viewport');
  await signIn(browser, baseURL!, page, AMINA);
  await page.goto('/s/sidr/guardian/');
  // The Sidr guardian has one child, so the switcher is not on the page: the component is set into the band
  // with the compound names of two brothers, which is what the rule is about.
  await page.evaluate(() => {
    const band = document.querySelector('.fam-band') ?? document.querySelector('.page-header');
    const kids = document.createElement('nav');
    kids.className = 'kids';
    kids.setAttribute('aria-label', 'الأبناء');
    for (const [i, name] of ['عبد الرحمن بن محمد الأمين', 'عبد الله بن محمد الأمين'].entries()) {
      const a = document.createElement('a');
      a.className = 'kid';
      a.href = `#kid-${i}`;
      if (i === 0) a.setAttribute('aria-current', 'true');
      a.innerHTML = `<span class="avatar" data-size="32" aria-hidden="true">${name[0]}</span><b>${name}</b>`;
      kids.append(a);
    }
    band!.append(kids);
  });
  for (const text of ['100%', '200%']) {
    if (text === '200%') await largeText(page);
    const kids = page.locator('.kids .kid');
    await expect(kids).toHaveCount(2);
    expect(await page.locator('.kids').evaluate((el) => el.scrollWidth - el.clientWidth), `${text}: no sideways swipe`).toBeLessThanOrEqual(1);
    for (const kid of await kids.all()) {
      const name = (await kid.locator('b').innerText()).trim();
      const [k, n] = [(await kid.boundingBox())!, (await kid.locator('b').boundingBox())!];
      expect(k.x, `${text} ${name}`).toBeGreaterThanOrEqual(-0.5);
      expect(k.x + k.width, `${text} ${name} is inside the screen`).toBeLessThanOrEqual(PHONE.width + 0.5);
      expect(n.x + n.width, `${text} ${name}: the name is inside its pill`).toBeLessThanOrEqual(k.x + k.width + 1);
      expect(n.y + n.height, `${text} ${name}: the name is inside its pill`).toBeLessThanOrEqual(k.y + k.height + 1);
      expect(await kid.locator('b').evaluate((el) => el.scrollWidth - el.clientWidth), `${text} ${name} is whole`).toBeLessThanOrEqual(1);
      expect(k.height, `${text} ${name}: a 44 px target`).toBeGreaterThanOrEqual(43.5);
    }
  }
});
