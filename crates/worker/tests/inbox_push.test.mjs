import assert from 'node:assert/strict';
import test from 'node:test';
import { encryptInboxPush, sendInboxFcm, sendInboxWebPush } from '../src/push.js';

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
    assert.equal(options.redirect, 'error');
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
