import { expect, test, type Page } from '@playwright/test';
import { needsDatabase } from '../auth/support';
import { SIDR_WEEKEND } from '../week';

// Every list of the demo school in one walk (feature 046): each view has a row (FR-031), every row has the one
// height on the web and at least 72 px on a phone (SC-002, 009 FR-040), and the first row is on screen without scrolling (SC-003).
needsDatabase(test.skip);

/** Views the demo school has nothing for on every day and hour, each with its reason. */
const EMPTY: Record<string, string> = {
  'office/today late': 'depends on the hour', 'office/today noteacher': 'depends on the day', 'office/today cancelled': 'depends on the day',
  'registers/outstanding ': 'nothing of today is late before the first lesson ends',
  'attendance/absent ': 'nobody is absent before the first register', 'attendance/absent called': 'the same', 'attendance/absent all': 'the same', 'attendance/absent announced': 'the same',
  'groups/*/progress attention': 'depends on the day and demo window',
  'groups/* repetition': 'depends on the day and demo window',
  'groups/* absent': 'depends on the day and demo window',
  'cover ': 'one day, which may have no absence', 'cover decided': 'the same',
  'registers ': 'today only, and nothing is left to take after the last lesson', 'registers sent': 'today only, and no register is sent before the first lesson', 'registers closed': 'depends on the day and hour (the correction window stays open into the next day)',
  'inbox/threads handover': 'every private thread has someone answering it', 'inbox/threads ': 'the administrator answers them', 'inbox/threads office': 'the administrator answers them',
  'office/groups/* ended': 'one class has a pupil who left, not this one',
  'finance/tuition/reconciliation': 'the current month may have no payment yet', 'finance/tuition/reconciliation ': 'its views are «today» and «this month»: the same',
  'students/import': 'a copy starts with no import (FR-013 of 010)',
  'admin/people address-unset': 'every adult of the demo has a form of address (a seed test holds it)',
  // The demo school keeps Sidr's Friday and Saturday weekend.
  ...(SIDR_WEEKEND ? { 'office/today ': 'no lesson on a weekend' } : {}),
};
/** Lists that follow something else on their page (tasks.md, deviations). */
const LOWER = ['office/timetables/versions', 'me'];

const LISTS: Record<string, string[]> = {
  director: [
    'students', 'guardians', 'office/staff', 'admin/employees', 'admin/people', 'office/groups', 'office/groups/*', 'groups/*/progress', 'office/inventory',
    'office/today', 'office/sessions?from=FROM&from_to=TO', 'office/extra-sessions', 'registers/outstanding', 'registers/release', 'cover', 'cover/absences',
    'attendance/absent', 'inbox/drafts', 'suggestions', 'inbox?view=sent', 'inbox/threads',
    'notifications', 'behaviour-notes', 'finance/tuition', 'finance/tuition/payers', 'finance/tuition/schedules',
    'finance/tuition/reconciliation', 'students/import', 'admin/audit', 'admin/campuses', 'admin/grants', 'admin/support',
    'admin/settings/extra-session-types', 'office/calendar', 'office/timetables/versions', 'office/publications',
  ],
  teacher: ['groups', 'groups/*', 'registers', 'absences', 'me'],
  administrator: ['inbox/threads'],
  guardian: ['inbox', 'statement'],
};

async function switchRole(page: Page, persona: string) {
  await page.waitForLoadState('networkidle');
  await page.request.post('/demo/role', { form: { persona, lang: 'ar' }, headers: { 'sec-fetch-site': 'same-origin' } });
}

for (const [role, lists] of Object.entries(LISTS)) {
  test(`046 the ${role}'s lists have rows in every view, one row height and a first row on screen`, async ({ page }, info) => {
    test.setTimeout(180_000);
    page.setDefaultTimeout(10_000);
    const phone = info.project.name === 'demo-phone';
    await page.setViewportSize(phone ? { width: 390, height: 844 } : { width: 1280, height: 900 });
    await page.goto('/');
    await page.getByTestId('persona-director').click();
    await expect(page).toHaveURL(/\/s\/demo-[0-9a-f]{8}\/director\/$/);
    const base = `/s/${new URL(page.url()).pathname.split('/')[2]}/${role}`;
    if (role !== 'director') await switchRole(page, role);

    const wrong: string[] = [];
    let group = '';
    for (const list of lists) {
      if (list.includes('*') && !group) {
        await page.goto(`${base}/${role === 'director' ? 'office/' : ''}groups`);
        group = (await page.locator('.dv-r a[href*="/groups/"]').first().getAttribute('href'))!.split('/groups/')[1].split(/[/?#]/)[0];
      }
      const around = (days: number) => new Date(Date.now() + days * 86_400_000).toISOString().slice(0, 10);
      const address = `${base}/${list.replace('*', group).replace('FROM', around(-14)).replace('TO', around(14))}`;
      const status = (await page.goto(address))!.status();
      if (status !== 200 || !(await page.locator('.dv').count())) {
        wrong.push(`${list}: ${status}, ${await page.locator('.dv').count()} lists`);
        continue;
      }
      const seen = await page.locator('.dv').first().evaluate((dv) => ({
        top: dv.querySelector('.dv-r')?.getBoundingClientRect(),
        // A phone row grows for a second line of details, and for a status and a button, or two buttons, under the text (046 FR-005).
        heights: [...new Set([...dv.querySelectorAll('.dv-r')].filter((r) => {
          const h = r.getBoundingClientRect().height;
          const style = getComputedStyle(r);
          return style.display === 'flex' ? h < 71 || h > (style.flexWrap === 'wrap' ? 119 : 88) : Math.abs(h - 56) > 1;
        }).map((r) => Math.round(r.getBoundingClientRect().height)))],
        views: [...dv.querySelectorAll('.dv-view')].map((a) => ({ href: a.getAttribute('href')!, text: a.textContent!.replace(/\s+/g, ' ').trim() })),
        wide: document.documentElement.scrollWidth - innerWidth,
      }));
      if (!LOWER.includes(list) && seen.top && seen.top.bottom > page.viewportSize()!.height) wrong.push(`${list}: first row ends at ${Math.round(seen.top.bottom)}`);
      if (seen.heights.length) wrong.push(`${list}: row heights ${seen.heights}`);
      if (seen.wide > 2) wrong.push(`${list}: page scrolls sideways by ${seen.wide}`);
      if (!seen.top && !seen.views.length && !EMPTY[list]) wrong.push(`${list}: no row`);
      for (const view of seen.views) {
        // «تحتاج قرارًا» leads to the cover desk (051), checked as «cover»: its one day may have no absence.
        if (list === 'cover/absences' && new URL(view.href, page.url()).pathname.endsWith('/cover')) continue;
        const body = await (await page.request.get(new URL(view.href, page.url()).href)).text();
        if (!/class="dv-r/.test(body) && !(`${list} ${new URL(view.href, page.url()).searchParams.get('view') ?? ''}` in EMPTY)) wrong.push(`${list}: view «${view.text}» is empty`);
      }
    }
    expect(wrong).toEqual([]);
  });
}
