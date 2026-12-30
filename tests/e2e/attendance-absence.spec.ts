// Teacher absence reporting, confirmation, on-behalf late reason, overlap and RTL (feature 004 US1 T046; V1-V3).
import { expect, test, type Page } from '@playwright/test';
import { AMINA, DIRECTOR, needsDatabase, sessionCookies } from './auth/support';
import { SIDR_WEEKEND } from './week';

const COORDINATOR = 'manager@sidr.example.test';
const NOUR_DIRECTOR = 'director@nour.example.test';

async function setWindow(page: Page, daysOffset: number, from: string, to: string) {
  const date = new Date(Date.now() + daysOffset * 86_400_000).toISOString().slice(0, 10);
  for (const [field, time] of [['starts_at', from], ['ends_at', to]]) {
    await page.locator(`#${field}`).fill(date);
    await page.locator(`#${field}_time`).fill(time);
  }
}

test.describe('004 US1: teacher absences and attendance settings', () => {
  test.beforeEach(({}, info) => needsDatabase(info.skip));

  test('Amina reports, overlap is refused in Arabic, coordinator confirms, director sees settings & RTL', async ({ browser, baseURL }, testInfo) => {
    const url = baseURL ?? 'http://localhost:8787';
    const dayOffset = (testInfo.project.name === 'phone' ? 20 : 12) + testInfo.retry * 2;
    const aminaCookies = await sessionCookies(browser, url, AMINA);
    const coordCookies = await sessionCookies(browser, url, COORDINATOR);
    const dirCookies = await sessionCookies(browser, url, DIRECTOR);

    const aminaCtx = await browser.newContext({ baseURL: url });
    await aminaCtx.addCookies(aminaCookies);
    const amina = await aminaCtx.newPage();

    await amina.goto('/s/sidr/teacher/absences/new');
    await expect(amina.locator('html')).toHaveAttribute('dir', 'rtl');
    await expect(amina.getByTestId('health-hint')).toBeVisible();

    await setWindow(amina, dayOffset, '07:30', '11:00');
    await amina.fill('#reason', 'ظرف عائلي');
    await amina.getByTestId('submit-absence-btn').click();
    await expect(amina).toHaveURL(/\/s\/sidr\/teacher\/absences\/[0-9a-f-]{36}/);
    await expect(amina.getByTestId('teacher-absence-summary')).toContainText('07:30');
    await expect(amina.getByTestId('teacher-absence-summary')).toContainText('11:00');
    const detailPath = new URL(amina.url()).pathname;
    const absenceId = detailPath.split('/').pop()!;

    // Overlap error in Arabic (V3).
    await amina.goto('/s/sidr/teacher/absences/new');
    await setWindow(amina, dayOffset, '08:00', '10:30');
    await amina.getByTestId('submit-absence-btn').click();
    await expect(amina.locator('.banner')).toContainText('تتداخل');

    // Coordinator confirms from /s/sidr/teacher/cover/absences/{id} (V1).
    const coordCtx = await browser.newContext({ baseURL: url });
    await coordCtx.addCookies(coordCookies);
    const coord = await coordCtx.newPage();
    await coord.goto(`/s/sidr/teacher/cover/absences/${absenceId}`);
    await expect(coord.getByTestId('confirm-absence-btn')).toBeVisible();
    await coord.getByTestId('confirm-absence-btn').click();
    await expect(coord.getByTestId('affected-sessions')).toBeVisible();

    // Office on-behalf entry after one of the teacher's lessons has started is refused without a late reason (V2,
    // FR-011). Amina teaches at 08:00 on every school day, and the fixtures hold no lesson before today, so the
    // refusal can be seen from then on; tests/access/tests/attendance_absence.rs holds it at any hour.
    const dirCtx = await browser.newContext({ baseURL: url });
    await dirCtx.addCookies(dirCookies);
    const dir = await dirCtx.newPage();
    await dir.goto('/s/sidr/director/absences/new');
    const hour = Number(new Intl.DateTimeFormat('en-GB', { hour: '2-digit', hourCycle: 'h23', timeZone: 'Africa/Algiers' }).format(new Date()));
    await dir.selectOption('#staff_id', { label: 'أمينة بوزيد' });
    if (!SIDR_WEEKEND && hour >= 9) {
      await setWindow(dir, 0, '07:30', '18:00');
      await dir.getByRole('button', { name: 'تسجيل غياب', exact: true }).click();
      await expect(dir.locator('.banner, .fmsg[data-kind=error]').first()).toContainText('بعد أن بدأت');
      await expect(dir.locator('#late_reason')).toHaveAttribute('required', '');
      // The refused form now requires a late reason, so the next entry starts from a new form.
      await dir.goto('/s/sidr/director/absences/new');
      await dir.selectOption('#staff_id', { label: 'أمينة بوزيد' });
    }
    // A past window that touches no lesson needs none (FR-011): it is recorded and confirmed on saving (FR-041).
    await setWindow(dir, testInfo.project.name === 'phone' ? -3 : -1, '08:00', '10:00');
    await dir.getByRole('button', { name: 'تسجيل غياب', exact: true }).click();
    await expect(dir.locator('.banner')).toContainText('تم تسجيل الغياب');
    await expect(dir.getByTestId('affected-sessions')).toBeVisible();

    // Attendance settings page in both Sidr and Nour (RTL).
    await dir.goto('/s/sidr/director/admin/attendance-settings');
    await expect(dir.locator('html')).toHaveAttribute('dir', 'rtl');
    await expect(dir.getByTestId('attendance-mode-card')).toBeVisible();

    const nourCookies = await sessionCookies(browser, url, NOUR_DIRECTOR);
    const nourCtx = await browser.newContext({ baseURL: url });
    await nourCtx.addCookies(nourCookies);
    const nour = await nourCtx.newPage();
    await nour.goto('/s/nour/director/admin/attendance-settings');
    await expect(nour.locator('html')).toHaveAttribute('dir', 'rtl');
    await expect(nour.getByTestId('attendance-mode-card')).toBeVisible();

    await Promise.all([aminaCtx.close(), coordCtx.close(), dirCtx.close(), nourCtx.close()]);
  });
});
