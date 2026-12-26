/* Feature 032 FR-045. A masked recording of the page, kept in memory and sent only with an error. */
(() => {
  const { endpoint, release, nonce, user, path, send } = window.mbTelemetry;
  const { host, pathname, searchParams } = new URL(endpoint);
  // Everything else is removed, so names, numbers and addresses held in attributes never leave.
  const layout = /^(class|id|style|dir|lang|type|role|rel|hidden|open|disabled|checked|selected|colspan|rowspan|rows|cols|width|height|data-(kind|state|variant|tone|theme|size|part|status)|rr_.*|_cssText)$/;
  const uuid = /[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}/gi;

  function strip(node) {
    if (Array.isArray(node)) return node.forEach(strip);
    if (!node || typeof node !== "object") return;
    for (const [key, value] of Object.entries(node)) {
      if (key === "attributes" && value && !Array.isArray(value)) {
        for (const [name, v] of Object.entries(value)) {
          if (!layout.test(name) && !(name === "value" && /^\**$/.test(v))) delete value[name];
        }
      } else if (key === "href" && typeof value === "string") node.href = path(value);
      else strip(value);
    }
  }

  // Replay's own click and network entries (type 5) carry selectors and addresses.
  function scrub(recording) {
    const cut = recording.indexOf("\n") + 1;
    const events = JSON.parse(recording.slice(cut)).filter((e) => e.type !== 5);
    strip(events);
    return recording.slice(0, cut) + JSON.stringify(events).replaceAll(location.origin, "").replaceAll(location.host, "").replace(uuid, "{id}");
  }

  const errors = [];
  // The SDK's envelopes are rebuilt from approved fields; anything that is not a recording is dropped.
  function transportSend([, items]) {
    const item = (type) => items.find(([header]) => header.type === type)?.[1];
    const event = item("replay_event");
    const recording = item("replay_recording");
    if (event && typeof recording === "string") {
      const body = scrub(recording);
      const { type, replay_id, segment_id, replay_type, event_id, timestamp, replay_start_timestamp, platform, sdk } = event;
      send([
        JSON.stringify({ event_id }),
        '{"type":"replay_event"}',
        JSON.stringify({
          type, replay_id, segment_id, replay_type, event_id, timestamp, replay_start_timestamp, platform, sdk,
          environment: "production", release: release ? `manbitna-web@${release}` : undefined,
          urls: (event.urls ?? []).map((url) => path(url).replace(uuid, "{id}")),
          error_ids: errors, trace_ids: [], user,
          request: { headers: { "User-Agent": navigator.userAgent } },
        }),
        JSON.stringify({ type: "replay_recording", length: new TextEncoder().encode(body).length }),
        body,
      ].join("\n"));
    }
    return Promise.resolve({ statusCode: 200 });
  }

  const sdk = document.createElement("script");
  sdk.src = "https://browser.sentry-cdn.com/11.29.0/bundle.replay.min.js";
  sdk.integrity = "sha384-O/tQ1iY6FLSykYii5n6sAAfqIjNSjpMjqhSS2H59qxjpsYRkuaBvK0n2XIywAGNl";
  sdk.crossOrigin = "anonymous";
  sdk.referrerPolicy = "no-referrer";
  sdk.nonce = nonce;
  sdk.onload = () => {
    const { Sentry } = window;
    const replay = Sentry.replayIntegration({
      useCompression: false, stickySession: false, minReplayDuration: 0,
      maskAllText: true, maskAllInputs: true, blockAllMedia: true,
    });
    Sentry.init({
      dsn: `https://${searchParams.get("sentry_key")}@${host}/${pathname.split("/")[2]}`,
      defaultIntegrations: false, integrations: [replay], sendClientReports: false,
      replaysSessionSampleRate: 0, replaysOnErrorSampleRate: 1,
      transport: () => ({ send: transportSend, flush: () => Promise.resolve(true) }),
    });
    // One recording per page: after it is sent the recorder stops.
    let id;
    window.mbReplay = (eventId) => {
      errors.push(eventId);
      if (!id) {
        id = replay.getReplayId();
        void replay.flush({ continueRecording: false });
      }
      return id;
    };
  };
  document.body.append(sdk);
})();
