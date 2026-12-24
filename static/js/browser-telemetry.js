/* Feature 032. Only fixed diagnostic fields enter the Sentry envelope. */
(() => {
  const { dataset, nonce } = document.currentScript;
  const { endpoint, screen, requestId: pageRequest, release } = dataset;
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

  // The sandbox gives the sender an opaque origin, even when the browser supplies an
  // Origin header on the POST. This function runs inside the frame via its srcdoc.
  function transport() {
    window.addEventListener("message", (e) => {
      if (e.source !== parent || !e.data?.endpoint || !Array.isArray(e.data.bodies)) return;
      for (const body of e.data.bodies) {
        void fetch(e.data.endpoint, {
          method: "POST", mode: "no-cors", credentials: "omit",
          referrerPolicy: "no-referrer", keepalive: true, body,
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

  // What a failed request was. The path keeps its shape only: non-word segments are replaced, the query dropped (FR-039).
  function failure(url, method) {
    const parts = url && new URL(url, location.href).pathname.split("/");
    return {
      target: parts?.map((p, i) => p && (/^(s|i|open|logos)$/.test(parts[i - 1]) || !/^[a-z-]+$/.test(p)) ? "{id}" : p).join("/"),
      method,
      online: navigator.onLine,
      page: document.visibilityState,
    };
  }

  // Which field a validation message belongs to, and whether it was left empty. Never its value.
  function fieldContext(el) {
    if (!el.matches(".fmsg[id]")) return {};
    const c = document.querySelector(`[aria-describedby~="${el.id}"]`);
    const field = el.id.replace(/[0-9a-f-]{36}/g, "{id}").replace(/-(error|msg)$/, "");
    if (!c) return { field };
    const filled = c.matches("fieldset") ? c.querySelector(":checked") : /box|radio/.test(c.type) ? c.checked : c.value;
    return { field, filled: filled ? "yes" : "no" };
  }

  function report(kind, code, action, meta = {}, frame, context = {}) {
    if (seen.size >= limit) return;
    const rid = requestId(meta.requestId);
    const status = validStatus(meta.status) ? meta.status : undefined;
    const fingerprint = [kind, code, screen, action];
    if (frame) fingerprint.push(frame.filename, String(frame.lineno), String(frame.colno));
    const key = JSON.stringify(rid && kind === "visible_error" ? [kind, code, rid, context.field] : [fingerprint, status, context.target]);
    if (seen.has(key)) return;
    seen.add(key);
    const id = crypto.randomUUID().replace(/-/g, "");
    const event = {
      event_id: id, platform: "javascript", environment: "production",
      release: release ? `manbitna-web@${release}` : undefined,
      timestamp: Date.now() / 1000, level: "error",
      message: code, fingerprint,
      tags: { kind, code, screen, action, request_id: rid, http_status: status && String(status), ...context },
    };
    if (frame) event.exception = { values: [{ type: code, stacktrace: { frames: [frame] } }] };
    pending.push([JSON.stringify({ event_id: id }), '{"type":"event"}', JSON.stringify(event)].join("\n"));
    flush();
  }

  function visible(code, action, meta, context) {
    report("visible_error", fixedCode.test(code) ? code : "feedback_error", action, meta, 0, context);
  }

  function scriptFrame(event) {
    if (!event.filename) return undefined;
    try {
      const file = new URL(event.filename, location.origin);
      if (file.origin === location.origin && /^\/js\/[a-z0-9._-]+\.js$/.test(file.pathname)) {
        return { filename: file.pathname, lineno: event.lineno, colno: event.colno, in_app: true };
      }
    } catch (_) {
      // Ignore invalid locations.
    }
    return undefined;
  }

  window.addEventListener("error", (e) => {
    if (e instanceof ErrorEvent) report("javascript", "uncaught_exception", "script", {}, scriptFrame(e));
  });
  window.addEventListener("unhandledrejection", (e) => {
    if (!networkErrors.has(e.reason) && e.reason?.name !== "AbortError") {
      report("javascript", "unhandled_rejection", "promise");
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

  // Keep the original result and rejection. The transport runs in its own frame,
  // so an unavailable telemetry endpoint cannot generate more telemetry.
  window.fetch = function (input, options) {
    return originalFetch.apply(this, arguments).catch((error) => {
      const signal = options?.signal ?? (input instanceof Request ? input.signal : undefined);
      if (error?.name === "TypeError" && !signal?.aborted && isAppRequest(input)) {
        networkErrors.add(error);
        report("network", "request_failed", "fetch", {}, 0, failure(input.url ?? input, (options ?? input).method ?? "GET"));
      }
      throw error;
    });
  };
  const htmxFailure = (code) => ({ detail }) =>
    report("network", code, "htmx", {}, 0, failure(detail.requestConfig?.path, detail.requestConfig?.verb));
  document.addEventListener("htmx:sendError", htmxFailure("request_failed"));
  document.addEventListener("htmx:timeout", htmxFailure("transport_timeout"));

  // Explicit shared UI hooks supply a request ID for that exact response.
  window.mbReportFeedback = (code, action, meta) => {
    try { visible(code, action, meta); } catch (_) { /* Reporting cannot interrupt the UI. */ }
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

  // The afterSwap event runs synchronously before mutations are delivered to the observer.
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
