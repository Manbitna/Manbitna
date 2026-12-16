// Entrance card scanner in the browser (027 US3; FR-014–FR-023). The camera and the barcode API are stubbed,
// so no real camera, QR or device is exercised here: those stay a manual check (see the PR).
import { expect, test, type Page } from '@playwright/test';
import { DIRECTOR, needsDatabase, sessionCookies } from '../auth/support';

const PAGE = '/s/sidr/director/office/scan';
const CODE = 'MB1-fictional-card';

const fragment = (outcome: string, extra = '') =>
  `<div class="scan-result" data-outcome="${outcome}" data-tone="ok" data-final="1"${extra}><p>${outcome}</p></div>`;

async function open(browser: Parameters<Parameters<typeof test>[2]>[0]['browser'], baseURL: string, stub: boolean) {
  const ctx = await browser.newContext({ baseURL, permissions: ['camera'] });
  await ctx.addCookies(await sessionCookies(browser, baseURL, DIRECTOR));
  const page = await ctx.newPage();
  if (stub) await stubCamera(page);
  return { ctx, page };
}

// A camera that yields one frame and a detector that reads CODE from it.
async function stubCamera(page: Page) {
  await page.addInitScript((code) => {
    const canvas = document.createElement('canvas');
    canvas.width = 64; canvas.height = 64;
    const g = canvas.getContext('2d')!;
    // A canvas stream only yields frames when the canvas changes.
    setInterval(() => g.fillRect(0, 0, 64, 1 + Math.random() * 63), 40);
    const media = (navigator as any).mediaDevices ?? ((navigator as any).mediaDevices = {});
    media.getUserMedia = async () => canvas.captureStream(5);
    media.enumerateDevices = async () => [];
    (window as any).BarcodeDetector = class { async detect() { return [{ rawValue: code }]; } };
  }, CODE);
}

test.describe('027 US3: entrance scanner page', () => {
  test.beforeEach(({}, info) => needsDatabase(info.skip));

  test('the page renders right to left with a start button and no camera before it is pressed', async ({ browser, baseURL }) => {
    const { ctx, page } = await open(browser, baseURL ?? 'http://localhost:8787', false);
    await page.goto(PAGE);
    await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
    await expect(page.getByTestId('scan-page')).toBeVisible();
    await expect(page.locator('[data-scan-start]')).toBeVisible();
    await expect(page.locator('[data-scan-video]')).toBeHidden();
    await ctx.close();
  });

  test('a scan posts the card text with a scan id and shows the answer', async ({ browser, baseURL }) => {
    const { ctx, page } = await open(browser, baseURL ?? 'http://localhost:8787', true);
    const posts: string[] = [];
    await page.route('**/office/scan', async (route) => {
      if (route.request().method() !== 'POST') return route.continue();
      posts.push(route.request().postData() ?? '');
      await route.fulfill({ contentType: 'text/html', body: fragment('accepted') });
    });
    await page.goto(PAGE);
    await page.locator('[data-scan-start]').click();
    await expect(page.getByTestId('scan-result').locator('[data-outcome="accepted"]')).toBeVisible();
    expect(posts[0]).toContain(`code=${encodeURIComponent(CODE)}`);
    expect(posts[0]).toMatch(/scan_id=[0-9a-f-]{36}/);
    await ctx.close();
  });

  test('offline shows a message and sends nothing', async ({ browser, baseURL }) => {
    const { ctx, page } = await open(browser, baseURL ?? 'http://localhost:8787', true);
    let sent = 0;
    await page.route('**/office/scan', (route) => {
      if (route.request().method() !== 'POST') return route.continue();
      sent += 1;
      return route.abort('internetdisconnected');
    });
    await page.goto(PAGE);
    await ctx.setOffline(true);
    await page.locator('[data-scan-start]').click();
    await expect(page.getByTestId('scan-result')).toContainText(/\S/);
    expect(sent).toBe(0);
    await ctx.close();
  });

  test('two eligible classes open a choice dialog; dismissing records nothing and closes it', async ({ browser, baseURL }) => {
    const { ctx, page } = await open(browser, baseURL ?? 'http://localhost:8787', true);
    const posts: string[] = [];
    const choose = `<div class="scan-result" data-outcome="choose" data-tone="warn" data-final="0"><dialog class="scan-dialog" data-scan-dialog>
      <h2>?</h2><ul><li><button type="button" data-choice="11111111-1111-4111-8111-111111111111">A</button></li></ul>
      <button type="button" data-scan-dismiss>x</button></dialog></div>`;
    await page.route('**/office/scan', async (route) => {
      if (route.request().method() !== 'POST') return route.continue();
      posts.push(route.request().postData() ?? '');
      await route.fulfill({ contentType: 'text/html', body: choose });
    });
    await page.goto(PAGE);
    await page.locator('[data-scan-start]').click();
    await expect(page.locator('dialog[open]')).toBeVisible();
    await page.locator('[data-scan-dismiss]').click();
    await expect(page.locator('dialog[open]')).toHaveCount(0);
    expect(posts.length).toBe(1);
    await ctx.close();
  });

  test('without BarcodeDetector the decoder loads after the camera starts and reads a printed card', async ({ browser, baseURL }) => {
    const url = baseURL ?? 'http://localhost:8787';
    const ctx = await browser.newContext({ baseURL: url, permissions: ['camera'] });
    await ctx.addCookies(await sessionCookies(browser, url, DIRECTOR));
    // A real card QR, as the office prints it.
    const printed = await ctx.request.post('/s/sidr/director/students/print-cards', {
      form: { q: 'عمر' },
      headers: { 'sec-fetch-site': 'same-origin' },
    });
    const card = /class="student-card-code" src="(data:image\/svg\+xml;base64,[^"]+)"/.exec(await printed.text());
    expect(card, 'a printed card with a QR').not.toBeNull();
    const page = await ctx.newPage();
    await page.addInitScript((src) => {
      delete (window as any).BarcodeDetector;
      const canvas = document.createElement('canvas');
      canvas.width = 640; canvas.height = 480;
      const g = canvas.getContext('2d')!;
      const img = new Image();
      img.src = src;
      const draw = () => { g.fillStyle = '#fff'; g.fillRect(0, 0, 640, 480); g.drawImage(img, 120, 40, 400, 400); };
      img.onload = () => setInterval(draw, 40);
      const media = (navigator as any).mediaDevices ?? ((navigator as any).mediaDevices = {});
      media.getUserMedia = async () => canvas.captureStream(25);
      media.enumerateDevices = async () => [];
    }, card![1]);
    const posts: string[] = [];
    await page.route('**/office/scan', async (route) => {
      if (route.request().method() !== 'POST') return route.continue();
      posts.push(route.request().postData() ?? '');
      await route.fulfill({ contentType: 'text/html', body: fragment('accepted') });
    });
    const decoderRequests: string[] = [];
    page.on('request', (r) => { if (r.url().includes('/js/vendor/qr-decode.js')) decoderRequests.push(r.url()); });
    await page.goto(PAGE);
    expect(decoderRequests, 'the decoder is not loaded with the page').toHaveLength(0);
    await page.locator('[data-scan-start]').click();
    await expect(page.getByTestId('scan-result').locator('[data-outcome="accepted"]')).toBeVisible({ timeout: 15000 });
    expect(decoderRequests).toHaveLength(1);
    expect(decodeURIComponent(posts[0])).toMatch(/code=\S{8,}/);
    await ctx.close();
  });
});
