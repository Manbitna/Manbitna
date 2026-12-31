import assert from 'node:assert/strict';
import test from 'node:test';
import { encryptInboxPush, sendInboxApns, sendInboxFcm, sendInboxWebPush } from '../src/push.js';

const decode = (value) => Buffer.from(value, 'base64url');

test('Web Push matches the RFC 8291 section 5 ciphertext', async () => {
  const alg = { name: 'ECDH', namedCurve: 'P-256' };
  const sender = decode('BP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8');
  const ephemeral = {
    publicKey: await crypto.subtle.importKey('raw', sender, alg, true, []),
    privateKey: await crypto.subtle.importKey('jwk', {
      kty: 'EC', crv: 'P-256', x: sender.subarray(1, 33).toString('base64url'),
      y: sender.subarray(33).toString('base64url'), d: 'yfWPiYE-n46HLnH0KqZOF1fJJU3MYrct3AELtAQ-oRw',
    }, alg, false, ['deriveBits']),
  };
  const payload = decode('V2hlbiBJIGdyb3cgdXAsIEkgd2FudCB0byBiZSBhIHdhdGVybWVsb24').toString('utf8');
  const recipient = decode('BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4');
  const result = await encryptInboxPush(
    payload, recipient, decode('BTBZMqHH6r4Tts7J_aSIgg'), ephemeral, decode('DGv6ra1nlYgDCS1FRnbzlw'),
  );
  assert.equal(Buffer.from(result).toString('base64url'),
    'DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27ml'
    + 'mlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A_yl95bQpu6cVPT'
    + 'pK4Mqgkf1CXztLVBSt2Ks3oZwbuwXPXLWyouBWLVWGNWQexSgSxsj_Qulcy4a-fN',
  );
});

test('Web Push refuses other origins before making a request', async () => {
  const original = globalThis.fetch;
  globalThis.fetch = () => assert.fail('an unapproved origin cannot be reached');
  try {
    assert.equal(await sendInboxWebPush('', '', '', 'https://push.example.test/1', '', '', 1, '{}'), 'refused');
  } finally {
    globalThis.fetch = original;
  }
});

test('FCM uses a cached OAuth token and classifies only its unregistered error as a lost device', async () => {
  const algorithm = {
    name: 'RSASSA-PKCS1-v1_5', modulusLength: 2048,
    publicExponent: new Uint8Array([1, 0, 1]), hash: 'SHA-256',
  };
  const { privateKey } = await crypto.subtle.generateKey(algorithm, true, ['sign', 'verify']);
  const pem = Buffer.from(await crypto.subtle.exportKey('pkcs8', privateKey)).toString('base64');
  const original = globalThis.fetch;
  let exchanges = 0;
  let deliveries = 0;
  globalThis.fetch = async (url, options) => {
    assert.equal(options.redirect, 'manual');
    if (url === 'https://oauth2.googleapis.com/token') {
      exchanges++;
      assert.ok(options.body.get('assertion').split('.').length === 3);
      return Response.json({ access_token: 'fictional-oauth-token', expires_in: 3600 });
    }
    assert.equal(url, 'https://fcm.googleapis.com/v1/projects/fictional/messages:send');
    assert.equal(options.headers.authorization, 'Bearer fictional-oauth-token');
    assert.equal(JSON.parse(options.body).message.android.ttl, '600s');
    switch (++deliveries) {
      case 1:
        return Response.json({}, { status: 429, headers: { 'Retry-After': '95' } });
      case 2:
        return Response.json({}, { status: 404 });
      default:
        return Response.json({ error: { details: [{
          '@type': 'type.googleapis.com/google.firebase.fcm.v1.FcmError', errorCode: 'UNREGISTERED',
        }] } }, { status: 404 });
    }
  };
  try {
    const send = () => sendInboxFcm('fictional', 'example@example.test', pem, 'test-device', 600, '{"id":"test"}');
    assert.equal(await send(), 'retry:95');
    assert.equal(await send(), 'refused');
    assert.equal(await send(), 'gone');
    assert.equal(exchanges, 1);
  } finally {
    globalThis.fetch = original;
  }
});

const apnsToken = 'ab'.repeat(32);

test('FCM does not follow OAuth redirects or forward credentials', async () => {
  const { privateKey } = await crypto.subtle.generateKey({
    name: 'RSASSA-PKCS1-v1_5', modulusLength: 2048,
    publicExponent: new Uint8Array([1, 0, 1]), hash: 'SHA-256',
  }, true, ['sign', 'verify']);
  const pem = Buffer.from(await crypto.subtle.exportKey('pkcs8', privateKey)).toString('base64');
  const original = globalThis.fetch;
  const urls = [];
  globalThis.fetch = async (url, options) => {
    urls.push(url);
    assert.equal(options.redirect, 'manual');
    return new Response(null, { status: 302, headers: { Location: 'https://redirect.example.test/' } });
  };
  try {
    assert.equal(await sendInboxFcm('fictional', 'redirect@example.test', pem, 'test-device', 600, '{}'), 'retry:0');
    assert.deepEqual(urls, ['https://oauth2.googleapis.com/token']);
  } finally {
    globalThis.fetch = original;
  }
});

const apnsPayload = JSON.stringify({ id: 'x', title: 'Fictional School', prompt: 'You have a new notice', path: '/inbox/open/n1' });

async function apnsKey() {
  const { privateKey, publicKey } = await crypto.subtle.generateKey({ name: 'ECDSA', namedCurve: 'P-256' }, true, ['sign', 'verify']);
  const body = Buffer.from(await crypto.subtle.exportKey('pkcs8', privateKey)).toString('base64');
  return { publicKey, pem: `-----BEGIN PRIVATE KEY-----\n${body}\n-----END PRIVATE KEY-----\n` };
}

// Runs sends against a stubbed fetch that answers with the queued responses, in order.
async function withApns(responses, run) {
  const original = globalThis.fetch;
  const calls = [];
  globalThis.fetch = async (url, options) => {
    assert.equal(options.redirect, 'manual');
    calls.push({ url, headers: options.headers, body: options.body });
    const next = responses[Math.min(calls.length, responses.length) - 1];
    return Response.json(next.body ?? {}, { status: next.status, headers: next.headers });
  };
  try {
    await run(calls);
  } finally {
    globalThis.fetch = original;
  }
}

const send = (key, team = 'TEAM123456', id = 'KEY1234567') =>
  sendInboxApns(team, id, key.pem, 'com.manbitna.app', 'api.sandbox.push.apple.com', apnsToken, 600, 'dispatch-1', apnsPayload);

test('APNs signs an ES256 provider token and sends the generic alert', async () => {
  const key = await apnsKey();
  await withApns([{ status: 200 }], async (calls) => {
    assert.equal(await send(key, 'TEAM000001', 'KEY0000001'), 'accepted');
    const [call] = calls;
    assert.equal(call.url, `https://api.sandbox.push.apple.com/3/device/${apnsToken}`);
    assert.equal(call.headers['apns-topic'], 'com.manbitna.app');
    assert.equal(call.headers['apns-push-type'], 'alert');
    assert.equal(call.headers['apns-priority'], '10');
    assert.equal(call.headers['apns-collapse-id'], 'dispatch-1');
    const expiration = Number(call.headers['apns-expiration']);
    assert.ok(Math.abs(expiration - (Date.now() / 1000 + 600)) < 5);
    assert.deepEqual(JSON.parse(call.body), {
      aps: { alert: { title: 'Fictional School', body: 'You have a new notice' }, sound: 'default' },
      path: '/inbox/open/n1',
    });
    const [scheme, jwt] = call.headers.authorization.split(' ');
    assert.equal(scheme, 'bearer');
    const [header, claims, signature] = jwt.split('.');
    assert.deepEqual(JSON.parse(Buffer.from(header, 'base64url')), { alg: 'ES256', kid: 'KEY0000001' });
    const payload = JSON.parse(Buffer.from(claims, 'base64url'));
    assert.equal(payload.iss, 'TEAM000001');
    assert.ok(Math.abs(payload.iat - Date.now() / 1000) < 5);
    const raw = Buffer.from(signature, 'base64url');
    assert.equal(raw.length, 64, 'JWS ES256 is raw r||s, not DER');
    assert.ok(await crypto.subtle.verify({ name: 'ECDSA', hash: 'SHA-256' }, key.publicKey, raw, Buffer.from(`${header}.${claims}`)));
  });
});

test('APNs reuses the provider token between sends', async () => {
  const key = await apnsKey();
  await withApns([{ status: 200 }], async (calls) => {
    assert.equal(await send(key, 'TEAM000002'), 'accepted');
    assert.equal(await send(key, 'TEAM000002'), 'accepted');
    assert.equal(calls.length, 2);
    assert.equal(calls[0].headers.authorization, calls[1].headers.authorization);
  });
});

test('APNs classifies a lost device: 410, BadDeviceToken and DeviceTokenNotForTopic', async () => {
  const key = await apnsKey();
  for (const response of [
    { status: 410, body: { reason: 'Unregistered' } },
    { status: 400, body: { reason: 'BadDeviceToken' } },
    { status: 400, body: { reason: 'DeviceTokenNotForTopic' } },
  ]) {
    await withApns([response], async () => assert.equal(await send(key, 'TEAM000003'), 'gone'));
  }
});

test('APNs does not retire the device or retry on other client errors', async () => {
  const key = await apnsKey();
  for (const response of [
    { status: 400, body: { reason: 'PayloadEmpty' } },
    { status: 403, body: { reason: 'BadCertificate' } },
    { status: 413, body: { reason: 'PayloadTooLarge' } },
  ]) {
    await withApns([response], async (calls) => {
      assert.equal(await send(key, 'TEAM000004'), 'refused');
      assert.equal(calls.length, 1);
    });
  }
});

test('APNs drops an expired provider token, signs a new one and retries once', async () => {
  const key = await apnsKey();
  const now = Date.now;
  let clock = now();
  Date.now = () => clock;
  try {
    await withApns([{ status: 200 }], async (calls) => {
      assert.equal(await send(key, 'TEAM000005'), 'accepted');
      clock += 5000;
      calls.length = 0;
    });
    await withApns([
      { status: 403, body: { reason: 'ExpiredProviderToken' } },
      { status: 200 },
    ], async (calls) => {
      assert.equal(await send(key, 'TEAM000005'), 'accepted');
      assert.equal(calls.length, 2);
      assert.notEqual(calls[0].headers.authorization, calls[1].headers.authorization);
    });
    await withApns([{ status: 403, body: { reason: 'InvalidProviderToken' } }], async (calls) => {
      assert.equal(await send(key, 'TEAM000005'), 'refused', 'a second refusal is permanent');
      assert.equal(calls.length, 2);
    });
  } finally {
    Date.now = now;
  }
});

test('APNs retries 429 and 5xx, honouring Retry-After', async () => {
  const key = await apnsKey();
  await withApns([{ status: 503 }], async () => assert.equal(await send(key, 'TEAM000006'), 'retry:0'));
  await withApns([{ status: 429, headers: { 'Retry-After': '95' } }], async () => {
    assert.equal(await send(key, 'TEAM000006'), 'retry:95');
  });
});

test('APNs treats a network failure as retryable and refuses unsafe input before any request', async () => {
  const key = await apnsKey();
  const original = globalThis.fetch;
  globalThis.fetch = async () => { throw new TypeError('network'); };
  try {
    assert.equal(await send(key, 'TEAM000007'), 'retry:0');
    globalThis.fetch = () => assert.fail('no request for invalid input');
    assert.equal(await sendInboxApns('T', 'K', key.pem, 'com.manbitna.app', 'push.example.test', apnsToken, 600, 'd', apnsPayload), 'refused');
    assert.equal(await sendInboxApns('T', 'K', key.pem, 'com.manbitna.app', 'api.push.apple.com', 'NOT-HEX', 600, 'd', apnsPayload), 'refused');
    assert.equal(await sendInboxApns('T', 'K', 'not a key', 'com.manbitna.app', 'api.push.apple.com', apnsToken, 600, 'd', apnsPayload), 'refused');
  } finally {
    globalThis.fetch = original;
  }
});

// 064 FR-033a: a changed lesson that starts within two hours is shown at once; one for later is not.
test('APNs marks a lesson changed soon time-sensitive', async () => {
  const key = await apnsKey();
  const alert = (event) => JSON.stringify({ id: 'x', title: 'Fictional School', prompt: 'Line', path: '/inbox/open/n3', category: 'school_notices', event });
  await withApns([{ status: 200 }], async (calls) => {
    for (const event of ['lesson_changed_soon', 'lesson_changed']) {
      assert.equal(await sendInboxApns('TEAM123456', 'KEY1234567', key.pem, 'com.manbitna.app',
        'api.sandbox.push.apple.com', apnsToken, 600, 'dispatch-3', alert(event)), 'accepted');
    }
    const [soon, later] = calls.map((call) => JSON.parse(call.body));
    assert.equal(soon.aps['interruption-level'], 'time-sensitive');
    assert.equal(later.aps['interruption-level'], undefined);
  });
});

// 037 FR-016 (amended 2026-12-20): only urgent presence requests are time-sensitive; every alert
// carries its category next to the path, never inside aps.
test('APNs marks only urgent presence requests time-sensitive and carries the category', async () => {
  const key = await apnsKey();
  const alert = (category) => JSON.stringify({ id: 'x', title: 'Fictional School', prompt: 'Line', path: '/inbox/open/n2', category });
  await withApns([{ status: 200 }], async (calls) => {
    for (const category of ['urgent_presence_requests', 'teacher_notes']) {
      assert.equal(await sendInboxApns('TEAM123456', 'KEY1234567', key.pem, 'com.manbitna.app',
        'api.sandbox.push.apple.com', apnsToken, 600, 'dispatch-2', alert(category)), 'accepted');
    }
    const [urgent, note] = calls.map((call) => JSON.parse(call.body));
    assert.equal(urgent.aps['interruption-level'], 'time-sensitive');
    assert.equal(urgent.category, 'urgent_presence_requests');
    assert.equal(note.aps['interruption-level'], undefined);
    assert.equal(note.category, 'teacher_notes');
    assert.equal(urgent.aps.category, undefined);
  });
});

test('FCM forwards the category and the urgent channel as string data', async () => {
  const algorithm = {
    name: 'RSASSA-PKCS1-v1_5', modulusLength: 2048,
    publicExponent: new Uint8Array([1, 0, 1]), hash: 'SHA-256',
  };
  const { privateKey } = await crypto.subtle.generateKey(algorithm, true, ['sign', 'verify']);
  const pem = Buffer.from(await crypto.subtle.exportKey('pkcs8', privateKey)).toString('base64');
  const original = globalThis.fetch;
  const sent = [];
  globalThis.fetch = async (url, options) => {
    if (url === 'https://oauth2.googleapis.com/token') {
      return Response.json({ access_token: 'fictional-oauth-token-2', expires_in: 3600 });
    }
    sent.push(JSON.parse(options.body).message.data);
    return Response.json({});
  };
  try {
    const payload = { id: 'x', title: 'Fictional School', prompt: 'Line', path: '/inbox/open/n3',
      category: 'urgent_presence_requests', channel: 'presence_urgent' };
    assert.equal(await sendInboxFcm('fictional', 'other@example.test', pem, 'test-device', 600, JSON.stringify(payload)), 'accepted');
    assert.deepEqual(sent[0], payload);
    assert.ok(Object.values(sent[0]).every((value) => typeof value === 'string'));
  } finally {
    globalThis.fetch = original;
  }
});

test('Web push service worker appends valid dispatch id on click and ignores malformed ids', async () => {
  const fs = await import('node:fs');
  const vm = await import('node:vm');
  const swPath = new URL('../../../static/sw/push.js', import.meta.url);
  const code = fs.readFileSync(swPath, 'utf8');
  const handlers = {};
  const shown = [];
  const opened = [];
  const context = {
    URL,
    self: {
      location: { origin: 'https://sidr.manbitna.com' },
      addEventListener: (name, fn) => { handlers[name] = fn; },
      registration: { showNotification: async (title, opts) => shown.push({ title, opts }) },
      clients: {
        matchAll: async () => [],
        openWindow: async (url) => opened.push(url),
      },
    },
  };
  vm.runInNewContext(code, context);
  const path = `/inbox/open/${'A'.repeat(43)}`;
  const goodId = '01940000-0000-7000-8000-000000000042';
  for (const id of [goodId, 'not-a-uuid']) {
    let wait;
    handlers.push({ data: { json: () => ({ id, title: 'School', prompt: 'Alert', path, category: 'school_notices' }) }, waitUntil: (p) => { wait = p; } });
    await wait;
  }
  assert.equal(shown.length, 2);
  assert.equal(shown[0].opts.data.dispatchId, goodId);
  assert.equal(shown[1].opts.data.dispatchId, undefined);
  for (const entry of shown) {
    let wait;
    handlers.notificationclick({ notification: { data: entry.opts.data, close() {} }, waitUntil: (p) => { wait = p; } });
    await wait;
  }
  assert.deepEqual(opened, [`${path}?d=${goodId}`, path]);
});
