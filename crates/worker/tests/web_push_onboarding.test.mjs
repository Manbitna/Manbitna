import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { runInNewContext } from "node:vm";

const script = readFileSync(new URL("../../../static/js/web-push-offer.js", import.meta.url), "utf8");

function page({ stored = new Map(), membership = "director", standalone = false, ios = false, supported = true, visibility = "visible", permission = "default", subscribed = false, configured = true, status = 200 } = {}) {
  const pageEvents = new Map();
  const windowEvents = new Map();
  const listeners = new Map();
  let requests = 0;
  let submits = 0;
  let probes = 0;
  const form = {
    hidden: true,
    dataset: { pushOffer: membership },
    action: "/director/inbox/preferences/push",
    addEventListener(type, cb) { listeners.set(type, cb); },
    querySelector(selector) { return selector === "[data-push-command]" ? this.command : fields.get(selector); },
    command: {},
  };
  const button = () => ({ hidden: true, addEventListener(type, cb) { this[type] = cb; }, focus() {} });
  const enable = button();
  const later = button();
  const help = button();
  const recovery = button();
  const unavailable = button();
  const fields = new Map([
    ["[data-push-enable]", enable], ["[data-push-later]", later], ["[data-push-help]", help],
    ["[data-push-recovery]", recovery], ["[data-push-failure]", unavailable],
  ]);
  const document = {
    visibilityState: visibility,
    activeElement: null,
    querySelector: () => form,
    addEventListener(type, cb) { pageEvents.set(type, cb); },
  };
  const navigator = { platform: ios ? "iPhone" : "Linux", serviceWorker: {} };
  const window = {
    isSecureContext: true,
    PushManager: class {},
    Notification: { permission },
    addEventListener(type, cb) { windowEvents.set(type, cb); },
    ManbitnaWebPush: {
      iosTab: () => ios && !standalone,
      canPush: () => supported,
      async hasSubscription() { return subscribed; },
      async submit() { requests++; submits++; return true; },
    },
  };
  runInNewContext(script, {
    document, navigator, window,
    location: { origin: "https://school.example" },
    matchMedia: () => ({ matches: standalone }),
    localStorage: { getItem: key => stored.get(key), setItem: (key, value) => stored.set(key, value) },
    async fetch() { probes++; return { ok: status === 200, json: async () => ({ membership, publicKey: configured ? "key" : null, registered: subscribed, command: "command" }) }; },
  });
  return { form, enable, later, help, recovery, document, pageEvents, windowEvents, listeners, restoreStatus: () => { status = 200; },
    requests: () => requests, submits: () => submits, probes: () => probes };
}

const settle = () => new Promise(resolve => setImmediate(resolve));

test("an eligible new visit offers activation without requesting consent", async () => {
  const view = page();
  await settle();
  assert.equal(view.form.hidden, false);
  assert.equal(view.enable.hidden, false);
  assert.equal(view.requests(), 0);
  await view.listeners.get("submit")({ preventDefault() {} });
  assert.equal(view.submits(), 1);
});

test("resuming a signed-in tab offers once and Later is scoped to the membership", async () => {
  const stored = new Map();
  const view = page({ stored, visibility: "hidden" });
  await settle();
  assert.equal(view.probes(), 0);
  view.document.visibilityState = "visible";
  view.pageEvents.get("visibilitychange")();
  await settle();
  assert.equal(view.form.hidden, false);
  view.later.click();
  const reload = page({ stored });
  const otherRole = page({ stored, membership: "teacher" });
  await settle();
  assert.equal(reload.form.hidden, true);
  assert.equal(otherRole.form.hidden, false);
  assert.equal(otherRole.requests(), 0);
});

test("iOS tab gives install guidance and its dismissal does not suppress standalone", async () => {
  const stored = new Map();
  const tab = page({ stored, ios: true });
  await settle();
  assert.equal(tab.help.hidden, false);
  assert.equal(tab.enable.hidden, true);
  tab.later.click();
  const installed = page({ stored, ios: true, standalone: true });
  await settle();
  assert.equal(installed.enable.hidden, false);
  assert.equal(installed.help.hidden, true);
});

test("enabled and unavailable contexts are skipped, blocked gets recovery", async () => {
  const active = page({ subscribed: true, permission: "granted" });
  const offline = page({ configured: false });
  const blocked = page({ permission: "denied" });
  await settle();
  assert.equal(active.form.hidden, true);
  assert.equal(offline.form.hidden, true);
  assert.equal(blocked.recovery.hidden, false);
  assert.equal(blocked.enable.hidden, true);
});

test("another tab hides the offer when the same membership chooses Later", async () => {
  const stored = new Map();
  const first = page({ stored });
  const other = page({ stored });
  await settle();
  assert.equal(other.form.hidden, false);
  first.later.click();
  other.windowEvents.get("storage")({ key: [...stored.keys()][0] });
  assert.equal(other.form.hidden, true);
});

test("an unsupported browser skips setup and a temporary outage can recover", async () => {
  const unsupported = page({ supported: false });
  const interrupted = page({ status: 503, permission: "granted" });
  await settle();
  assert.equal(unsupported.probes(), 0);
  assert.equal(interrupted.form.hidden, true);
  interrupted.restoreStatus();
  await interrupted.windowEvents.get("pageshow")();
  assert.equal(interrupted.form.hidden, false);
  assert.equal(interrupted.submits(), 0, "existing browser permission is not consent to subscribe");
});
