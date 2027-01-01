import { expect, test } from '@playwright/test';

const origin = 'https://school.example.test';
const ingest = 'https://o1.ingest.us.sentry.io/api/2/envelope/?sentry_version=7&sentry_key=fixture';
const documentId = '01a29f0f-861e-76d3-9c11-ec536792de3a';
const responseId = '01a29f0f-861e-76d3-9c11-ec536792de3b';
const marker = 'fictional-private-marker';
const assets = process.env.MANBITNA_STATIC_DIR || 'static';
const csp = "default-src 'self'; script-src 'self' 'nonce-fixture'; connect-src 'self' https://o1.ingest.us.sentry.io; frame-ancestors 'none'";
const html = `<!doctype html><meta charset="utf-8">
  <script defer src="/js/browser-telemetry.js" nonce="fixture" data-endpoint="${ingest}" data-screen="/{role}/timetables/{id}"
    data-request-id="${documentId}" data-release="5bda712"></script>
  <script defer src="/js/htmx.min.js"></script><script defer src="/js/toast.js"></script>
  <p class="banner" data-kind="error">${marker}</p>
  <p class="banner" data-kind="error" hidden>${marker}</p>
  <input aria-describedby="name_ar-error" value="">
  <p class="fmsg" id="name_ar-error" data-kind="error">${marker}</p>
  <input aria-describedby="${responseId}-reason-error" value="${marker}">
  <p class="fmsg" id="${responseId}-reason-error" data-kind="error">${marker}</p>
  <button id="submit" hx-get="/save" hx-target="#result">Save</button>
  <button id="broken" hx-get="/htmx-failure">Read</button>
  <div id="result"></div><div id="mb-toasts"></div>`;

test('reports visible 2xx feedback and browser failures with private envelopes', async ({ page }) => {
  const events: { tags: Record<string, string>; message: string }[] = [];
  await page.route((url) => url.href === ingest, async (route) => {
    const body = route.request().postData()!;
    const headers = await route.request().allHeaders();
    expect(headers.referer).toBeUndefined();
    expect(headers.cookie).toBeUndefined();
    expect(headers.origin).toBe('null');
    expect(body).not.toContain(marker);
    expect(body).not.toContain(origin);
    events.push(JSON.parse(body.split('\n')[2]));
    await route.fulfill({ status: 200 });
  });
  await page.route(`${origin}/js/*`, async (route) => {
    const name = new URL(route.request().url()).pathname.split('/').pop();
    await route.fulfill({ path: `${assets}/js/${name}`, contentType: 'text/javascript' });
  });
  await page.route(`${origin}/save`, (route) => route.fulfill({
    status: 200,
    contentType: 'text/html',
    headers: {
      'X-Request-ID': responseId,
      'HX-Trigger': JSON.stringify({ toast: { message: marker, errorCode: 'slot_clash', requestId: responseId } }),
    },
    body: `<div class="banner" data-kind="error">${marker}</div>`,
  }));
  await page.route(`${origin}/technical-failure/**`, (route) => route.abort());
  await page.route(`${origin}/htmx-failure`, (route) => route.abort());
  await page.route(`${origin}/`, (route) => route.fulfill({
    contentType: 'text/html', body: html, headers: { 'Content-Security-Policy': csp },
  }));

  await page.goto(`${origin}/`);
  await expect.poll(() => events.length).toBe(3);
  expect(events[0].tags).toMatchObject({ kind: 'visible_error', code: 'banner_error', request_id: documentId });
  expect(events.slice(1).map((e) => e.tags)).toEqual([
    expect.objectContaining({ code: 'field_error', field: 'name_ar', filled: 'no' }),
    expect.objectContaining({ code: 'field_error', field: '{id}-reason', filled: 'yes' }),
  ]);
  expect(events[1]).toMatchObject({ level: 'warning', message: 'field_error name_ar', fingerprint: ['visible_error', 'field_error', 'name_ar'] });
  await page.click('#submit');
  await expect.poll(() => events.length).toBe(5);
  expect(events.map((e) => e.tags)).toEqual(expect.arrayContaining([
    expect.objectContaining({ kind: 'visible_error', code: 'slot_clash', request_id: responseId }),
    expect.objectContaining({ kind: 'visible_error', code: 'banner_error', request_id: responseId, http_status: '200' }),
  ]));

  await page.evaluate(async (privateText) => {
    document.dispatchEvent(new CustomEvent('toast', { detail: { message: privateText } }));
    const controller = new AbortController();
    controller.abort();
    await fetch('/canceled', { signal: controller.signal }).catch(() => {});
    await fetch(`/technical-failure/${privateText}-42?${privateText}`).catch(() => {});
    setTimeout(() => { throw new Error(privateText); }, 0);
    setTimeout(() => { void Promise.reject(new Error(privateText)); }, 0);
  }, marker);
  await page.click('#broken');
  await expect.poll(() => events.length).toBe(9);
  expect(events.map((e) => e.tags)).toEqual(expect.arrayContaining([
    expect.objectContaining({ kind: 'network', action: 'fetch', method: 'GET', target: '/technical-failure/{id}', online: true, page: 'visible' }),
    expect.objectContaining({ kind: 'network', action: 'htmx', method: 'get', target: '/htmx-failure' }),
    expect.objectContaining({ kind: 'javascript', code: 'uncaught_exception' }),
    expect.objectContaining({ kind: 'javascript', code: 'unhandled_rejection' }),
  ]));
  for (const { tags } of events.slice(5)) expect(tags.request_id).toBeUndefined();
});

test('a request lost because the person left the page is not reported', async ({ page }) => {
  const events: unknown[] = [];
  await page.route((url) => url.href === ingest, async (route) => {
    events.push(route.request().postData());
    await route.fulfill({ status: 200 });
  });
  await page.route(`${origin}/js/browser-telemetry.js`, (route) => route.fulfill({
    path: `${assets}/js/browser-telemetry.js`, contentType: 'text/javascript',
  }));
  await page.route(`${origin}/lost`, (route) => route.abort());
  await page.route(`${origin}/`, (route) => route.fulfill({
    contentType: 'text/html',
    headers: { 'Content-Security-Policy': csp },
    body: html.slice(0, html.indexOf('<script defer src="/js/htmx.min.js"')) + '<body></body>',
  }));
  await page.goto(`${origin}/`);
  await page.evaluate(async () => {
    await fetch('/lost').catch(() => {});
    window.dispatchEvent(new PageTransitionEvent('pagehide'));
  });
  await page.waitForTimeout(1500);
  expect(events).toEqual([]);
});

test('the browser reporter bounds and drains offline events when the tab reconnects', async ({ page }) => {
  let delivered = 0;
  await page.route((url) => url.href === ingest, async (route) => {
    delivered += 1;
    await route.fulfill({ status: 200 });
  });
  await page.route(`${origin}/js/browser-telemetry.js`, (route) => route.fulfill({
    path: `${assets}/js/browser-telemetry.js`, contentType: 'text/javascript',
  }));
  await page.route(`${origin}/`, (route) => route.fulfill({
    contentType: 'text/html',
    headers: { 'Content-Security-Policy': csp },
    body: html.slice(0, html.indexOf('<script defer src="/js/htmx.min.js"')) + '<body></body>',
  }));
  await page.addInitScript(() => Object.defineProperty(navigator, 'onLine', { value: false, configurable: true }));
  await page.goto(`${origin}/`);
  await page.evaluate(() => {
    const report = (window as Window & { mbReportFeedback: (code: string, action: string) => void }).mbReportFeedback;
    for (let i = 0; i < 50; i++) report(`fixture_${i}`, 'banner');
  });
  expect(delivered).toBe(0);
  await page.evaluate(() => {
    Object.defineProperty(navigator, 'onLine', { value: true });
    window.dispatchEvent(new Event('online'));
  });
  await expect.poll(() => delivered).toBe(12);
});

test('a report says who hit it, on what device, and what led there', async ({ page }) => {
  const events: any[] = [];
  await page.route((url) => url.href === ingest, async (route) => {
    const body = route.request().postData()!;
    expect(body).not.toContain(marker);
    events.push(JSON.parse(body.split('\n')[2]));
    await route.fulfill({ status: 200 });
  });
  const signedIn = (membership: string) => `<!doctype html><meta charset="utf-8">
    <script defer src="/js/browser-telemetry.js" nonce="fixture" data-endpoint="${ingest}" data-screen="/s/{slug}/{role}/students"
      data-request-id="${documentId}" data-release="5bda712" data-user="account-1" data-email="someone@example.test"
      data-membership="${membership}" data-school="school-1" data-role="director" data-skip-replay></script>
    <script defer src="/js/fixture-caller.js"></script>
    <form action="/s/fixture-school/director/students" method="post"><input name="n" value="${marker}"><button>Save</button></form>`;
  await page.route(`${origin}/js/*`, async (route) => {
    const name = new URL(route.request().url()).pathname.split('/').pop();
    if (name === 'fixture-caller.js') {
      await route.fulfill({
        contentType: 'text/javascript',
        body: `function saveStudent() { return fetch('/students/42?q=${marker}'); }\nfunction explode() { null.boom; }\ndocument.addEventListener('submit', (e) => e.preventDefault());`,
      });
    } else {
      await route.fulfill({ path: `${assets}/js/${name}`, contentType: 'text/javascript' });
    }
  });
  await page.route(`${origin}/students/**`, (route) => route.fulfill({ status: 500, headers: { 'X-Request-ID': responseId } }));
  for (const [path, membership] of [['/first', 'member-1'], ['/second', 'member-1'], ['/other', 'member-2']]) {
    await page.route(`${origin}${path}`, (route) => route.fulfill({
      contentType: 'text/html', body: signedIn(membership), headers: { 'Content-Security-Policy': csp },
    }));
  }

  await page.goto(`${origin}/first`);
  await page.click('button');
  await page.evaluate('saveStudent()');
  await expect.poll(() => events.length).toBe(1);
  expect(events[0].tags).toMatchObject({ code: 'server_error', http_status: '500', request_id: responseId, membership: 'member-1', school: 'school-1', role: 'director' });
  expect(events[0].user).toEqual({ id: 'account-1', email: 'someone@example.test' });
  expect(events[0].request.headers['User-Agent']).toBeTruthy();
  expect(events[0].contexts.device.screen_width_pixels).toBeGreaterThan(0);
  expect(events[0].contexts.culture.timezone).toBeTruthy();
  expect(events[0].exception.values[0].stacktrace.frames.at(-1)).toMatchObject({ filename: '/js/fixture-caller.js', function: 'saveStudent' });

  await page.goto(`${origin}/second`);
  await page.evaluate('setTimeout(explode, 0)');
  await expect.poll(() => events.length).toBe(2);
  expect(events[1].exception.values[0].type).toBe('TypeError');
  expect(events[1].exception.values[0].stacktrace.frames.at(-1)).toMatchObject({ function: 'explode', lineno: 2 });
  expect(events[1].breadcrumbs.map((c: any) => [c.category, c.data.route ?? c.data.screen, c.data.status])).toEqual([
    ['screen', '/s/{slug}/{role}/students', undefined],
    ['action', '/s/{id}/director/students', undefined],
    ['api', '/students/{id}', 500],
    ['screen', '/s/{slug}/{role}/students', undefined],
  ]);

  // Another membership in the same tab starts clean (032 edge case).
  await page.goto(`${origin}/other`);
  await page.evaluate('setTimeout(explode, 0)');
  await expect.poll(() => events.length).toBe(3);
  expect(events[2].breadcrumbs).toHaveLength(1);
});

test('an error on a signed-in page sends one masked recording, and nothing without an error', async ({ page }) => {
  const bodies: string[] = [];
  await page.route((url) => url.href === ingest, async (route) => {
    bodies.push(route.request().postData()!);
    await route.fulfill({ status: 200 });
  });
  await page.route(`${origin}/js/*`, async (route) => {
    const name = new URL(route.request().url()).pathname.split('/').pop();
    await route.fulfill({ path: `${assets}/js/${name}`, contentType: 'text/javascript' });
  });
  await page.route(`${origin}/students/${documentId}?q=${marker}`, (route) => route.fulfill({
    contentType: 'text/html', headers: { 'Content-Security-Policy': csp },
    body: `<!doctype html><meta charset="utf-8"><title>${marker}</title>
      <script defer src="/js/browser-telemetry.js" nonce="fixture" data-endpoint="${ingest}" data-screen="/students/{id}"
        data-user="${responseId}" data-email="someone@example.test"></script>
      <h1 title="${marker}" data-guardian-name="${marker}">${marker}</h1>
      <a href="tel:${marker}" aria-label="${marker}">${marker}</a>
      <img src="/${marker}.png" alt="${marker}"><input value="${marker}">
      <input type="hidden" value="${marker}"><a id="row-${documentId}" href="/students/${documentId}">x</a>`,
  }));

  await page.goto(`${origin}/students/${documentId}?q=${marker}`);
  // The real recorder from Sentry's CDN, checked against its integrity hash.
  await page.waitForFunction(() => 'mbReplay' in window);
  await page.waitForTimeout(500);
  expect(bodies).toEqual([]);

  await page.evaluate(() => setTimeout(() => { throw new Error('boom'); }, 0));
  await expect.poll(() => bodies.length).toBe(2);
  const replay = bodies.find((body) => body.includes('"type":"replay_event"'))!;
  const error = JSON.parse(bodies.find((body) => body !== replay)!.split('\n')[2]);
  const sent = JSON.parse(replay.split('\n')[2]);
  expect(error.contexts.replay.replay_id).toBe(sent.replay_id);
  expect(sent.error_ids).toEqual([error.event_id]);
  expect(sent.urls).toEqual(['/students/{id}']);
  for (const secret of [marker, documentId, 'school.example.test']) expect(replay).not.toContain(secret);
  expect(replay).toContain('"type":2');
});
