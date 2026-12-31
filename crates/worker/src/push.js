const encoder = new TextEncoder();
const utf8 = (text) => encoder.encode(text);
const oauthUrl = "https://oauth2.googleapis.com/token";
const fcmScope = "https://www.googleapis.com/auth/firebase.messaging";
const webPushOrigins = new Set([
  "https://fcm.googleapis.com",
  "https://updates.push.services.mozilla.com",
  "https://web.push.apple.com",
]);

function join(...arrays) {
  const result = new Uint8Array(arrays.reduce((sum, array) => sum + array.length, 0));
  let offset = 0;
  for (const array of arrays) {
    result.set(array, offset);
    offset += array.length;
  }
  return result;
}

function encode(bytes) {
  return btoa(String.fromCharCode(...new Uint8Array(bytes))).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

function decode(value) {
  return Uint8Array.from(atob(value.replace(/-/g, "+").replace(/_/g, "/")), (char) => char.charCodeAt(0));
}

async function jwt(algorithm, claims, key, signingAlgorithm) {
  const header = encode(utf8(JSON.stringify({ typ: "JWT", alg: algorithm })));
  const body = encode(utf8(JSON.stringify(claims)));
  const input = `${header}.${body}`;
  return `${input}.${encode(await crypto.subtle.sign(signingAlgorithm, key, utf8(input)))}`;
}

function retry(response) {
  const value = response?.headers.get("retry-after");
  if (value == null) return "retry:0";
  const seconds = /^\d+$/.test(value) ? Number(value) : Math.ceil((Date.parse(value) - Date.now()) / 1000);
  return `retry:${Math.min(82800, Math.max(0, seconds || 0))}`;
}

async function providerFetch(url, options) {
  try {
    // Older Workers do not support redirect: "error". Manual mode still prevents credentials
    // from being forwarded to a redirect target; treat redirects as unavailable.
    const response = await fetch(url, { ...options, redirect: "manual", signal: AbortSignal.timeout(10000) });
    return [301, 302, 303, 307, 308].includes(response.status) ? null : response;
  } catch {
    return null;
  }
}

let oauthCache;

async function exchangeToken(email, pem, now) {
  const algorithm = { name: "RSASSA-PKCS1-v1_5", hash: "SHA-256" };
  let assertion;
  try {
    const pkcs8 = decode(pem.replace(/-----BEGIN PRIVATE KEY-----|-----END PRIVATE KEY-----|\s/g, ""));
    const key = await crypto.subtle.importKey("pkcs8", pkcs8, algorithm, false, ["sign"]);
    assertion = await jwt("RS256", { iss: email, scope: fcmScope, aud: oauthUrl, iat: now, exp: now + 3600 }, key, algorithm);
  } catch {
    return { outcome: "refused" };
  }
  const response = await providerFetch(oauthUrl, {
    method: "POST",
    body: new URLSearchParams({
      grant_type: "urn:ietf:params:oauth:grant-type:jwt-bearer",
      assertion,
    }),
  });
  if (!response?.ok) return { outcome: retry(response) };
  try {
    const body = await response.json();
    if (typeof body.access_token !== "string" || !Number.isFinite(body.expires_in) || body.expires_in <= 0) {
      return { outcome: "refused" };
    }
    return { token: body.access_token, expires: now + Math.min(body.expires_in, 3600) };
  } catch {
    return { outcome: "retry:0" };
  }
}

async function tokenFor(email, pem) {
  const now = Math.floor(Date.now() / 1000);
  if (oauthCache?.email === email && oauthCache.pem === pem) {
    if (oauthCache.pending) return oauthCache.pending;
    if (oauthCache.expires > now + 60) return oauthCache;
  }
  const pending = exchangeToken(email, pem, now);
  oauthCache = { email, pem, pending };
  const result = await pending;
  if (oauthCache?.pending === pending) {
    oauthCache = result.token ? { email, pem, ...result } : undefined;
  }
  return result;
}

export async function sendInboxFcm(project, email, pem, device, ttl, payload) {
  if (!/^[a-z0-9][a-z0-9-]{0,62}$/.test(project)) return "refused";
  const auth = await tokenFor(email, pem);
  if (!auth.token) return auth.outcome;
  const response = await providerFetch(`https://fcm.googleapis.com/v1/projects/${project}/messages:send`, {
    method: "POST",
    headers: {
      "authorization": `Bearer ${auth.token}`,
      "content-type": "application/json",
    },
    body: JSON.stringify({
      message: { token: device, data: JSON.parse(payload), android: { ttl: `${ttl}s` } },
    }),
  });
  if (response?.ok) return "accepted";
  if (response?.status === 401 && oauthCache?.token === auth.token) {
    oauthCache = undefined;
    return "retry:0";
  }
  if (response?.status === 404) {
    // An incorrect project can also return 404. Only FCM's token error retires the device.
    try {
      const body = await response.json();
      if (body.error?.details?.some((detail) =>
        detail["@type"] === "type.googleapis.com/google.firebase.fcm.v1.FcmError"
        && detail.errorCode === "UNREGISTERED")) return "gone";
    } catch {
      return "retry:0";
    }
  }
  if (!response || response.status === 429 || response.status >= 500) return retry(response);
  return "refused";
}

const apnsTokenLifetime = 50 * 60;
const apnsHosts = /^api(\.sandbox)?\.push\.apple\.com$/;
let apnsCache;

// JWS ES256 wants the raw r||s signature that Web Crypto returns, not DER.
async function apnsProviderToken(teamId, keyId, pem, now) {
  const id = `${teamId}\n${keyId}\n${pem}`;
  if (apnsCache?.id === id && apnsCache.expires > now) return apnsCache.token;
  const pkcs8 = decode(pem.replace(/-----BEGIN PRIVATE KEY-----|-----END PRIVATE KEY-----|\\n|\s/g, ""));
  const key = await crypto.subtle.importKey("pkcs8", pkcs8, { name: "ECDSA", namedCurve: "P-256" }, false, ["sign"]);
  const input = `${encode(utf8(JSON.stringify({ alg: "ES256", kid: keyId })))}.${encode(utf8(JSON.stringify({ iss: teamId, iat: now })))}`;
  const signature = await crypto.subtle.sign({ name: "ECDSA", hash: "SHA-256" }, key, utf8(input));
  const token = `${input}.${encode(signature)}`;
  apnsCache = { id, token, expires: now + apnsTokenLifetime };
  return token;
}

async function apnsReason(response) {
  try {
    return (await response.json()).reason;
  } catch {
    return undefined;
  }
}

export async function sendInboxApns(teamId, keyId, pem, topic, host, token, ttl, collapseId, payload) {
  if (!apnsHosts.test(host) || !/^[0-9a-f]{64,200}$/.test(token) || !topic || !teamId || !keyId) return "refused";
  let body;
  try {
    const alert = JSON.parse(payload);
    const aps = { alert: { title: alert.title, body: alert.prompt }, sound: "default" };
    // 037 FR-016 and 066 FR-033a: urgent presence requests and a lesson that starts within two hours break
    // through as time-sensitive; never critical.
    if (alert.category === "urgent_presence_requests" || alert.event === "lesson_changed_soon") aps["interruption-level"] = "time-sensitive";
    // 038 FR-031: the notification category whose quick replies need the phone unlocked.
    if (alert.apnsCategory === "PRESENCE_URGENT") aps.category = "PRESENCE_URGENT";
    body = JSON.stringify({
      aps,
      path: alert.path,
      ...(typeof alert.category === "string" ? { category: alert.category } : {}),
      ...(typeof alert.event === "string" ? { event: alert.event } : {}),
    });
  } catch {
    return "refused";
  }
  for (let attempt = 0; attempt < 2; attempt++) {
    const now = Math.floor(Date.now() / 1000);
    let authorization;
    try {
      authorization = `bearer ${await apnsProviderToken(teamId, keyId, pem, now)}`;
    } catch {
      return "refused";
    }
    const response = await providerFetch(`https://${host}/3/device/${token}`, {
      method: "POST",
      headers: {
        authorization,
        "apns-topic": topic,
        "apns-push-type": "alert",
        "apns-priority": "10",
        "apns-expiration": String(now + ttl),
        "apns-collapse-id": collapseId,
        "content-type": "application/json",
      },
      body,
    });
    if (response?.status === 200) return "accepted";
    if (!response || response.status === 429 || response.status >= 500) return retry(response);
    if (response.status === 410) return "gone";
    const reason = await apnsReason(response);
    if (response.status === 400 && (reason === "BadDeviceToken" || reason === "DeviceTokenNotForTopic")) return "gone";
    if (response.status === 403 && (reason === "ExpiredProviderToken" || reason === "InvalidProviderToken") && attempt === 0) {
      apnsCache = undefined;
      continue;
    }
    return "refused";
  }
  return "refused";
}

async function hkdf(input, salt, info, bits) {
  const key = await crypto.subtle.importKey("raw", input, "HKDF", false, ["deriveBits"]);
  return new Uint8Array(await crypto.subtle.deriveBits({ name: "HKDF", hash: "SHA-256", salt, info }, key, bits));
}

// RFC 8291 section 3 and RFC 8188 section 2. A small notice alert fits in a single record.
export async function encryptInboxPush(payload, recipient, secret, ephemeral, salt) {
  const peer = await crypto.subtle.importKey("raw", recipient, { name: "ECDH", namedCurve: "P-256" }, false, []);
  const sender = new Uint8Array(await crypto.subtle.exportKey("raw", ephemeral.publicKey));
  const shared = await crypto.subtle.deriveBits({ name: "ECDH", public: peer }, ephemeral.privateKey, 256);
  const input = await hkdf(shared, secret, join(utf8("WebPush: info\0"), recipient, sender), 256);
  const cek = await hkdf(input, salt, utf8("Content-Encoding: aes128gcm\0"), 128);
  const nonce = await hkdf(input, salt, utf8("Content-Encoding: nonce\0"), 96);
  const key = await crypto.subtle.importKey("raw", cek, "AES-GCM", false, ["encrypt"]);
  const plain = join(utf8(payload), Uint8Array.of(2));
  if (plain.length > 3993) throw new Error("alert record is too large");
  const cipher = await crypto.subtle.encrypt({ name: "AES-GCM", iv: nonce }, key, plain);
  const record = Uint8Array.of(0, 0, 16, 0, sender.length);
  return join(salt, record, sender, new Uint8Array(cipher));
}

export async function sendInboxWebPush(jwk, expectedKey, subject, endpoint, p256dh, auth, ttl, payload) {
  let destination;
  let authorization;
  let body;
  try {
    destination = new URL(endpoint);
    if (!webPushOrigins.has(destination.origin) || destination.username || destination.password || destination.hash) return "refused";
    if (!/^(mailto:[^\s]+@[^\s]+|https:\/\/[^\s]+)$/.test(subject)) return "refused";
    const credentials = JSON.parse(jwk);
    const publicKey = encode(join(Uint8Array.of(4), decode(credentials.x), decode(credentials.y)));
    if (publicKey !== expectedKey) return "refused";
    const key = await crypto.subtle.importKey("jwk", credentials, { name: "ECDSA", namedCurve: "P-256" }, false, ["sign"]);
    const claims = { aud: destination.origin, exp: Math.floor(Date.now() / 1000) + 3600, sub: subject };
    const signed = await jwt("ES256", claims, key, { name: "ECDSA", hash: "SHA-256" });
    authorization = `vapid t=${signed}, k=${publicKey}`;
    const ephemeral = await crypto.subtle.generateKey({ name: "ECDH", namedCurve: "P-256" }, true, ["deriveBits"]);
    body = await encryptInboxPush(payload, decode(p256dh), decode(auth), ephemeral, crypto.getRandomValues(new Uint8Array(16)));
  } catch {
    return "refused";
  }
  const response = await providerFetch(destination, {
    method: "POST",
    headers: {
      authorization,
      "content-type": "application/octet-stream",
      "content-encoding": "aes128gcm",
      ttl: String(ttl),
    },
    body,
  });
  if (response?.ok) return "accepted";
  if (response?.status === 404 || response?.status === 410) return "gone";
  if (!response || response.status === 429 || response.status >= 500) return retry(response);
  return "refused";
}
