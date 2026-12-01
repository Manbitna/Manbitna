// Teacher absence reporting, confirmation, on-behalf late reason, overlap and RTL (feature 004 US1 T046; V1-V3).
import { expect, test } from '@playwright/test';
import { AMINA, DIRECTOR, needsDatabase, sessionCookies } from './auth/support';

const COORDINATOR = 'manager@sidr.example.test';
const NOUR_DIRECTOR = 'director@nour.example.test';

function isoLocal(daysOffset: number, hhmm: string): string {
  const d = new Date(Date.now() + daysOffset * 86_400_000).toISOString().slice(0, 10);
  return `${d}T${hhmm}`;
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

    const start = isoLocal(dayOffset, '07:30');
    const end = isoLocal(dayOffset, '11:00');
    await amina.fill('#starts_at', start);
    await amina.fill('#ends_at', end);
    await amina.fill('#reason', 'ظرف عائلي');
    await amina.getByTestId('submit-absence-btn').click();
    await expect(amina).toHaveURL(/\/s\/sidr\/teacher\/absences\/[0-9a-f-]{36}/);
    const detailPath = new URL(amina.url()).pathname;
    const absenceId = detailPath.split('/').pop()!;

    // Overlap error in Arabic (V3).
    await amina.goto('/s/sidr/teacher/absences/new');
    await amina.fill('#starts_at', isoLocal(dayOffset, '08:00'));
    await amina.fill('#ends_at', isoLocal(dayOffset, '10:30'));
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

    // Office on-behalf entry after start without late reason is refused (V2).
    const dirCtx = await browser.newContext({ baseURL: url });
    await dirCtx.addCookies(dirCookies);
    const dir = await dirCtx.newPage();
    await dir.goto('/s/sidr/director/absences/new');
    const staffOpts = await dir.locator('#staff_id option').evaluateAll((opts) => opts.map((o) => (o as HTMLOptionElement).value).filter(Boolean));
    expect(staffOpts.length).toBeGreaterThan(0);
    await dir.selectOption('#staff_id', staffOpts[0]);
    await dir.fill('#starts_at', isoLocal(-1, '08:00'));
    await dir.fill('#ends_at', isoLocal(-1, '10:00'));
    await dir.getByRole('button', { name: 'إرسال البلاغ' }).click();
    await expect(dir.locator('.banner')).toContainText('بعد أن بدأت');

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
