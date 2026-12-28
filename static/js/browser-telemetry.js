/* Feature 032. Only fixed diagnostic fields, and who is signed in (FR-042), enter the Sentry envelope. */
(() => {
  const { dataset, nonce } = document.currentScript;
  const { endpoint, screen, requestId: pageRequest, release, user, email, membership, school, role } = dataset;
  if (!endpoint || !nonce || typeof window.fetch !== "function") return;

  const originalFetch = window.fetch;
  const seen = new Set();
  const networkErrors = new WeakSet();
  const pending = [];
  const limit = 12;
  const uuid = /^[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}$/i;
  const fixedCode = /^[a-z][a-z0-9_]{0,63}$/;
  const validStatus = (status) => Number.isInteger(status) && status >= 100 && status <= 599;
  const requestId = (id) => typeof id === "string" && uuid.test(id) ? id : undefined;
  let frame;
  let ready = false;

  // Runs in the sandboxed frame, so the POST has an opaque origin.
  function transport() {
    window.addEventListener("message", (e) => {
      if (e.source !== parent || !e.data?.endpoint || !Array.isArray(e.data.bodies)) return;
      for (const body of e.data.bodies) {
        void fetch(e.data.endpoint, {
          method: "POST", mode: "no-cors", credentials: "omit",
          referrerPolicy: "no-referrer", keepalive: body.length < 20000, body,
        }).catch(() => {});
      }
    });
    parent.postMessage("manbitna-telemetry-ready", "*");
  }

  function flush() {
    if (!navigator.onLine || !pending.length) return;
    if (!frame) {
      frame = document.createElement("iframe");
      frame.hidden = true;
      frame.setAttribute("sandbox", "allow-scripts");
      frame.referrerPolicy = "no-referrer";
      frame.srcdoc = `<script nonce="${nonce}">(${transport.toString()})()<\/script>`;
      document.body.append(frame);
    } else if (ready) {
      frame.contentWindow.postMessage({ endpoint, bodies: pending.splice(0) }, "*");
    }
  }

  window.addEventListener("message", (e) => {
    if (frame && e.source === frame.contentWindow && e.data === "manbitna-telemetry-ready") {
      ready = true;
      flush();
    }
  });

  // FR-039: path shape only.
  function failure(url, method) {
    const parts = url && new URL(url, location.href).pathname.split("/");
    return {
      target: parts?.map((p, i) => p && (/^(s|i|open|logos)$/.test(parts[i - 1]) || !/^[a-z-]+$/.test(p)) ? "{id}" : p).join("/"),
      method,
      online: navigator.onLine,
      page: document.visibilityState,
    };
  }

  // FR-038: leaving or hiding the page cancels its requests without aborting their signal. Wait, then
  // report only a failure the person was still there for.
  let left = false;
  window.addEventListener("pagehide", () => { left = true; });
  window.addEventListener("pageshow", () => { left = false; });
  function lost(code, action, script, context) {
    if (context.page !== "visible") return;
    setTimeout(() => {
      if (!left && document.visibilityState === "visible") report("network", code, action, {}, script, context);
    }, 1000);
  }

  // FR-043: what came before, kept per tab and dropped when the person or school changes.
  const store = "mb-trail";
  const owner = membership || "";
  let trail = [];
  try {
    const saved = JSON.parse(sessionStorage.getItem(store));
    if (saved?.owner === owner) trail = saved.trail;
  } catch (_) {}
  function crumb(category, data) {
    trail.push({ timestamp: Date.now() / 1000, category, level: "info", data });
    trail = trail.slice(-50);
    try { sessionStorage.setItem(store, JSON.stringify({ owner, trail })); } catch (_) {}
  }
  // One API call, with the keys the apps use; a 5xx is also an error of its own, as on the phones.
  const request = (url, method, status, id, stack) => {
    const context = failure(url, method);
    crumb("api", { method: String(context.method).toUpperCase(), route: context.target, status, request_id: requestId(id) });
    if (status >= 500) report("network", "server_error", "request", { requestId: id, status }, script({ stack }), context);
  };
  crumb("screen", { screen, request_id: requestId(pageRequest) });

  // Field name and empty flag, never the value.
  function fieldContext(el) {
    if (!el.matches(".fmsg[id]")) return {};
    const c = document.querySelector(`[aria-describedby~="${el.id}"]`);
    const field = el.id.replace(/[0-9a-f-]{36}/g, "{id}").replace(/-(error|msg)$/, "");
    if (!c) return { field };
    const filled = c.matches("fieldset") ? c.querySelector(":checked") : /box|radio/.test(c.type) ? c.checked : c.value;
    return { field, filled: filled ? "yes" : "no" };
  }

  function report(kind, code, action, meta = {}, script, context = {}) {
    if (seen.size >= limit) return;
    const rid = requestId(meta.requestId);
    const status = validStatus(meta.status) ? meta.status : undefined;
    // FR-037: a refused field is one issue wherever it shows, and each field its own.
    const fingerprint = context.field ? [kind, code, context.field] : [kind, code, screen, action];
    const top = script?.frames?.at(-1);
    if (top) fingerprint.push(top.filename, String(top.lineno), String(top.colno));
    const key = JSON.stringify(rid && kind === "visible_error" ? [kind, code, rid, context.field] : [fingerprint, status, context.target]);
    if (seen.has(key)) return;
    seen.add(key);
    const id = crypto.randomUUID().replace(/-/g, "");
    // FR-045: a field message is the form doing its job, not an error worth a recording.
    const replay = code === "field_error" ? undefined : window.mbReplay?.(id);
    const event = {
      event_id: id, platform: "javascript", environment: "production",
      release: release ? `manbitna-web@${release}` : undefined,
      timestamp: Date.now() / 1000, level: kind === "visible_error" ? "warning" : "error",
      message: context.field ? `${code} ${context.field}` : code, fingerprint,
      tags: { kind, code, screen, action, request_id: rid, http_status: status && String(status), membership, school, role, replayId: replay, ...context },
      user: user ? { id: user, email } : undefined,
      contexts: { ...device(), replay: replay && { replay_id: replay } },
      breadcrumbs: trail,
      // Sentry reads the browser and operating system from this (FR-044).
      request: { headers: { "User-Agent": navigator.userAgent } },
    };
    if (script) event.exception = { values: [{ type: script.type || code, stacktrace: { frames: script.frames } }] };
    pending.push([JSON.stringify({ event_id: id }), '{"type":"event"}', JSON.stringify(event)].join("\n"));
    flush();
  }

  // FR-044: what the phones say about the device. Browser and OS come from the User-Agent above.
  function device() {
    const { timeZone } = Intl.DateTimeFormat().resolvedOptions();
    return {
      device: {
        screen_width_pixels: window.screen.width, screen_height_pixels: window.screen.height, screen_density: devicePixelRatio,
        orientation: window.screen.orientation?.type, online: navigator.onLine,
        processor_count: navigator.hardwareConcurrency,
        memory_size: navigator.deviceMemory && navigator.deviceMemory * 2 ** 30,
        connection_type: navigator.connection?.effectiveType,
      },
      culture: { locale: navigator.language, timezone: timeZone },
      viewport: { width: innerWidth, height: innerHeight },
      app: { app_start_time: new Date(performance.timeOrigin).toISOString() },
    };
  }

  function visible(code, action, meta, context) {
    const safe = fixedCode.test(code) ? code : "feedback_error";
    report("visible_error", safe, action, meta, 0, context);
    crumb("feedback", { code: safe });
  }

  // FR-044: the site's own frames and the error's class name. Never the message.
  function ownFrame(url, line, col, name) {
    try {
      const file = new URL(url, location.origin);
      if (file.origin === location.origin && /^\/js\/[a-z0-9._-]+\.js$/.test(file.pathname)) {
        return { abs_path: file.href, filename: file.pathname, function: name, lineno: Number(line), colno: Number(col), in_app: true };
      }
    } catch (_) {}
  }

  function script(error, event) {
    const frames = [];
    // Only stack lines that end in a position count, so message text cannot pose as a frame.
    for (const line of String(error?.stack ?? "").split("\n")) {
      const [, chrome, other, url, row, col] = /^\s*(?:at (?:([\w$.<> \[\]]+) \()?|([\w$.<>]*)@)?(https?:\/\/[^\s()]+?):(\d+):(\d+)\)?$/.exec(line) ?? [];
      const frame = url && ownFrame(url, row, col, chrome || other || undefined);
      if (frame) frames.unshift(frame);
    }
    const last = !frames.length && event?.filename && ownFrame(event.filename, event.lineno, event.colno);
    if (last) frames.push(last);
    const type = /^[A-Za-z]{0,30}Error$/.test(error?.name) ? error.name : undefined;
    return frames.length || type ? { type, frames: frames.slice(-20) } : undefined;
  }

  window.addEventListener("error", (e) => {
    if (e instanceof ErrorEvent) report("javascript", "uncaught_exception", "script", {}, script(e.error, e));
  });
  window.addEventListener("unhandledrejection", (e) => {
    if (!networkErrors.has(e.reason) && e.reason?.name !== "AbortError") {
      report("javascript", "unhandled_rejection", "promise", {}, script(e.reason));
    }
  });
  window.addEventListener("online", flush);

  function isAppRequest(input) {
    try {
      return new URL(input instanceof Request ? input.url : input, location.href).origin === location.origin;
    } catch (_) {
      return false;
    }
  }

  // Keep the original result and rejection.
  window.fetch = function (input, options) {
    const method = options?.method ?? input?.method ?? "GET";
    // Taken now: by the time the request fails, the caller is off the stack.
    const stack = new Error().stack?.replace(/^.*browser-telemetry\.js.*$/gm, "");
    return originalFetch.apply(this, arguments).then((response) => {
      try {
        if (isAppRequest(input)) request(input.url ?? input, method, response.status, response.headers.get("X-Request-ID"), stack);
      } catch (_) {}
      return response;
    }, (error) => {
      const signal = options?.signal ?? (input instanceof Request ? input.signal : undefined);
      if (error?.name === "TypeError" && !signal?.aborted && isAppRequest(input)) {
        networkErrors.add(error);
        lost("request_failed", "fetch", script({ name: error.name, stack }), failure(input.url ?? input, method));
      }
      throw error;
    });
  };
  const htmxFailure = (code) => ({ detail }) =>
    lost(code, "htmx", 0, failure(detail.requestConfig?.path, detail.requestConfig?.verb));
  document.addEventListener("htmx:afterRequest", ({ detail }) => {
    const { xhr, requestConfig } = detail;
    if (xhr?.status) request(requestConfig.path, requestConfig.verb, xhr.status, xhr.getResponseHeader("X-Request-ID"));
  });
  document.addEventListener("submit", ({ target }) => {
    const { target: route, method } = failure(target.getAttribute("action") || location.pathname, target.getAttribute("method") || "GET");
    crumb("action", { method: method.toUpperCase(), route });
  }, true);
  document.addEventListener("htmx:sendError", htmxFailure("request_failed"));
  document.addEventListener("htmx:timeout", htmxFailure("transport_timeout"));

  window.mbReportFeedback = (code, action, meta) => {
    try { visible(code, action, meta); } catch (_) {}
  };

  const selector = "[data-report-problem], [data-kind=error]:is(.banner, .fmsg):not(.form-failure, [data-report-managed])";
  const owners = new WeakMap();
  const reported = new WeakMap();
  const feedback = (root) => {
    if (!(root instanceof Element)) return [];
    return root.matches(selector) ? [root, ...root.querySelectorAll(selector)] : root.querySelectorAll(selector);
  };
  const initial = { requestId: pageRequest };
  for (const el of feedback(document.documentElement)) owners.set(el, initial);

  function scan(root) {
    for (const el of feedback(root)) {
      if (el.closest("[hidden], [aria-hidden=true]") || !(el.checkVisibility?.({ checkVisibilityCSS: true }) ?? el.getClientRects().length)) continue;
      const code = el.dataset.reportProblem || (el.classList.contains("fmsg") ? "field_error" : "banner_error");
      if (reported.get(el) === code) continue;
      reported.set(el, code);
      visible(code, el.matches(".empty[data-report-problem]") ? "page" : "banner", owners.get(el), fieldContext(el));
    }
  }
  scan(document.documentElement);

  // FR-045: load the recorder after the page for signed-in users outside voice calls.
  if (user && !("skipReplay" in dataset)) {
    window.mbTelemetry = {
      endpoint, release, nonce, user: { id: user, email },
      path: (url) => failure(url).target,
      send: (body) => { pending.push(body); flush(); },
    };
    const load = () => document.body.append(Object.assign(document.createElement("script"), { src: "/js/replay.js", nonce }));
    if (document.readyState === "complete") load();
    else window.addEventListener("load", load);
  }

  // Runs before the observer sees the swap.
  document.addEventListener("htmx:afterSwap", (e) => {
    const { xhr, elt } = e.detail;
    if (!xhr) return;
    const meta = { requestId: xhr.getResponseHeader("X-Request-ID"), status: xhr.status };
    for (const el of feedback(elt)) owners.set(el, meta);
  });
  const observer = new MutationObserver((changes) => {
    for (const change of changes) {
      if (change.type === "attributes") scan(change.target);
      else for (const node of change.addedNodes) scan(node);
    }
  });
  observer.observe(document.body, {
    subtree: true, childList: true, attributes: true,
    attributeFilter: ["hidden", "open", "data-kind", "data-report-problem", "aria-hidden"],
  });
})();
