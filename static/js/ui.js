/* Manbitna UI helpers (009 T037, T053): what native <dialog> cannot do. No strings. Reason gate,
   invoker fallback, sheets, call sheet (002), needs-attention list (027 FR-030), filter forms without
   htmx, selected tab in view, failed writes (015 FR-002), and the palette's loader (044): its script
   is fetched on first use, the search page if that fails. */
(() => {
  // Only the home and account load install.js. Keep the same platform gate on the rail.
  if (document.querySelector('[data-install-rail], [data-school-install]') &&
      /^(Win|Mac)/.test(navigator.platform) && !/Android|iPhone|iPad|iPod/.test(navigator.userAgent) &&
      !(navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1)) {
    document.documentElement.setAttribute('data-install-desktop', '');
    window.addEventListener('appinstalled', () => document.documentElement.removeAttribute('data-install-desktop'));
  }
  // The key hint names this machine's key; the server cannot know it (044 FR-002).
  if (/^(Mac|iP)/.test(navigator.platform))
    document.querySelectorAll(".rail-search kbd").forEach((k) => (k.textContent = "⌘ K"));
  const palette = document.getElementById("spotlight");
  const wake = (e, asked) => {
    if (!asked || !palette || palette.dataset.ready) return;
    e.preventDefault();
    e.target.closest?.("dialog")?.close();
    palette.dataset.ready = "1";
    const s = Object.assign(document.createElement("script"), { src: "/js/spotlight.js" });
    s.onerror = () => location.assign(palette.dataset.href);
    document.head.append(s);
  };
  document.addEventListener("click", (e) => wake(e, !e.metaKey && !e.ctrlKey && e.target.closest(`[data-spotlight],a[href="${palette?.dataset.href}"]`)));
  document.addEventListener("keydown", (e) => wake(e, (e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k"));
  const openers = new WeakMap();
  const focusError = (root) =>
    root.querySelector('[aria-invalid="true"]')?.focus();
  const modal = (sheet, opener) => {
    if (opener) openers.set(sheet, opener);
    if (!sheet.matches(":modal")) {
      sheet.removeAttribute("open");
      sheet.showModal();
    }
    focusError(sheet);
  };
  const gate = (area) => {
    const ok = area.closest("dialog")?.querySelector("[data-confirm]");
    if (ok) ok.disabled = area.value.trim().length < 3;
  };
  const floatNotice = (el) => {
    if (el.dataset.toastBound) return;
    el.dataset.toastBound = "1";
    let timer = 0;
    let left = el.querySelector(".banner-action") ? 8000 : 4000;
    let started = 0;
    const run = (ms) => {
      clearTimeout(timer);
      left = ms;
      started = Date.now();
      timer = setTimeout(() => el.remove(), ms);
    };
    const pause = () => {
      clearTimeout(timer);
      left -= Date.now() - started;
    };
    const resume = () => run(Math.max(left, 1000));
    el.addEventListener("mouseenter", pause);
    el.addEventListener("mouseleave", resume);
    el.addEventListener("focusin", pause);
    el.addEventListener("focusout", resume);
    run(left);
  };
  const init = (root) => {
    root.querySelectorAll("dialog:is(.sheet, [data-modal])[open], dialog.sheet:target").forEach((d) =>
      modal(d, document.querySelector(`[href="#${CSS.escape(d.id)}"]`)),
    );
    root.querySelectorAll("[data-reason]").forEach(gate);
    root.querySelectorAll('.tab[aria-selected="true"]').forEach((t) =>
      t.scrollIntoView({ inline: "center", block: "nearest" }),
    );
    root.querySelectorAll('.app-page .banner[data-kind="success"]:has(.banner-close)').forEach(floatNotice);
    focusError(root);
  };
  const native = "commandForElement" in HTMLButtonElement.prototype;
  const failed = (form) => form.querySelector(".form-failure");
  const fail = (e, state) => {
    const { elt, requestConfig, xhr } = e.detail;
    const form = elt.closest?.("form");
    const tpl = document.getElementById("form-failure");
    if (!form || !tpl || requestConfig?.verb === "get") return;
    failed(form)?.remove();
    const box = tpl.content.firstElementChild.cloneNode(true);
    box.dataset.state = state;
    box.dataset.kind = state === "rejected" ? "error" : "warning";
    box.querySelector("[data-check]").href = location.href;
    const at = form.querySelector(".sheet-actions, .dialog-actions, [type=submit]");
    if (at) at.before(box);
    else form.append(box);
    window.mbReportFeedback?.(
      xhr?.getResponseHeader("X-Manbitna-Problem-Code") || (state === "rejected" ? "form_rejected" : "form_unconfirmed"),
      "form",
      { requestId: xhr?.getResponseHeader("X-Request-ID"), status: xhr?.status },
    );
    box.focus();
  };

  document.addEventListener("change", (e) => {
    const form = e.target.closest?.("form[data-filter-form]");
    if (form && !window.htmx && form.requestSubmit) form.requestSubmit();
  });
  document.addEventListener("input", (e) => {
    if (e.target.matches?.("[data-reason]")) gate(e.target);
  });
  document.addEventListener("click", (e) => {
    const t = e.target;
    const cmd = t.closest?.("[commandfor]");
    if (cmd && !native) {
      const d = document.getElementById(cmd.getAttribute("commandfor"));
      const c = cmd.getAttribute("command");
      if (d && c === "show-modal") d.showModal();
      else if (d && c === "close") d.close();
    }
    // The people list opens its editor over the list; without script the link is the editor's own page.
    const edit = t.closest?.(".dv a[href*='/edit']");
    const editor = document.querySelector("dialog[data-person-editor]");
    if (edit && editor && window.htmx && !e.button && !(e.metaKey || e.ctrlKey || e.shiftKey)) {
      e.preventDefault();
      openers.set(editor, edit);
      window.htmx.ajax("GET", edit.href, { source: edit, target: "#person-edit-body", swap: "innerHTML" });
      return;
    }
    const open = t.closest?.("[data-call-open],[data-sheet-open],.dv a[href^='#']");
    const sheet = open && document.getElementById(
      open.dataset.callOpen || open.dataset.sheetOpen || open.hash.slice(1),
    );
    if (sheet?.showModal) {
      e.preventDefault();
      modal(sheet, open);
    }
    const shut = t.closest?.("[data-sheet-close]");
    if (shut) {
      e.preventDefault();
      shut.closest("dialog")?.close();
    }
    const more = t.closest?.("[data-attention-toggle]");
    if (more) {
      // 027 FR-030: «عرض الكل (n)» shows or hides the rows past the fifth in place; opening moves focus
      // to the first new row so the keyboard continues where the list continues.
      const open = more.getAttribute("aria-expanded") !== "true";
      more.setAttribute("aria-expanded", String(open));
      const rows = more.closest("[data-block]").querySelectorAll("[data-attention-extra]");
      rows.forEach((r) => { r.hidden = !open; });
      if (open) rows[0]?.querySelector("a")?.focus();
    }
    const gone = t.closest?.("[data-dismiss]");
    if (gone) gone.closest(gone.dataset.dismiss)?.remove();
    const again = t.closest?.("[data-retry]");
    if (again) {
      const form = again.closest("form");
      failed(form)?.remove();
      form.requestSubmit();
    }
    if (t.matches?.("dialog.sheet")) t.close();
  });
  document.addEventListener(
    "close",
    (e) => {
      if (location.hash === `#${e.target.id}`) {
        history.replaceState(history.state, "", location.pathname + location.search);
      }
      openers.get(e.target)?.focus();
      e.target.querySelectorAll?.("[data-reason]").forEach((a) => {
        a.value = "";
        gate(a);
      });
      openers.delete(e.target);
    },
    true,
  );
  document.addEventListener("htmx:beforeSwap", (e) => {
    if ((e.detail.xhr.status === 422 && (e.detail.target.closest("[data-person-editor]") || e.detail.requestConfig?.elt?.matches("[data-swap-refusal]")))
        || (e.detail.xhr.status === 409 && e.detail.requestConfig?.elt?.matches("[data-swap-refusal]"))) {
      e.detail.shouldSwap = true;
      e.detail.isError = false;
    }
  });
  document.addEventListener("htmx:beforeRequest", (e) => {
    e.detail.elt.closest?.("form")?.querySelector(".form-failure")?.remove();
  });
  // A refusal is final; a 5xx, a lost connection or a timeout may have reached the school.
  let interruptionSource;
  document.addEventListener("htmx:responseError", (e) => {
    const { xhr, elt, requestConfig } = e.detail;
    fail(e, xhr.status < 500 ? "rejected" : "unconfirmed");
    // Enhanced writes already have an inline refusal. A failed fragment read also needs feedback
    // on pages that don't load the toast component.
    if (window.mbToast || ![503, 504].includes(xhr.status)) return;
    if (elt.closest?.("form") && requestConfig?.verb !== "get") return;
    const trigger = xhr.getResponseHeader("HX-Trigger");
    const main = document.getElementById("main");
    if (!trigger || !main) return;
    let message;
    try { message = JSON.parse(trigger).toast?.message; } catch (_) { return; }
    if (!message) return;
    let notice = main.querySelector("[data-request-interruption]");
    if (!notice) {
      notice = document.createElement("p");
      notice.className = "banner t-small";
      notice.dataset.kind = "warning";
      notice.dataset.requestInterruption = "";
      notice.setAttribute("role", "alert");
      main.prepend(notice);
    }
    notice.textContent = message;
    window.mbReportFeedback?.(xhr.getResponseHeader("X-Manbitna-Problem-Code") || "request_interrupted", "banner", {
      requestId: xhr.getResponseHeader("X-Request-ID"), status: xhr.status,
    });
    interruptionSource = elt;
  });
  document.addEventListener("htmx:afterRequest", (e) => {
    if (e.detail.successful && e.detail.elt === interruptionSource) {
      document.querySelector("[data-request-interruption]")?.remove();
      interruptionSource = undefined;
    }
  });
  document.addEventListener("htmx:sendError", (e) => fail(e, "unconfirmed"));
  document.addEventListener("htmx:timeout", (e) => fail(e, "unconfirmed"));
  document.addEventListener("htmx:afterSwap", (e) => {
    // A tab swaps only its panel: move the selection to it.
    const tab = e.detail.requestConfig?.elt;
    if (tab?.matches?.('[role="tab"]')) {
      tab.parentElement.querySelectorAll('[role="tab"]').forEach((t) => {
        t.setAttribute("aria-selected", String(t === tab));
        if (t === tab) t.dataset.selected = "true";
        else delete t.dataset.selected;
      });
    }
    init(e.target);
    const d = e.target.closest("dialog[data-person-editor]");
    if (d) modal(d);
  });
  init(document);
  if (location.search.includes("notice=")) {
    const url = new URL(location.href);
    if (url.searchParams.has("notice")) {
      url.searchParams.delete("notice");
      history.replaceState(history.state, "", url.pathname + url.search + url.hash);
    }
  }

  // A portrait that cannot be loaded leaves the initial under it (the CSP refuses inline handlers).
  const broken = (img) => img.matches?.(".profile-avatar img") && img.remove();
  document.addEventListener("error", (e) => broken(e.target), true);
  document.querySelectorAll(".profile-avatar img").forEach((img) => img.complete && !img.naturalWidth && broken(img));

  // A form names the page it was sent from, so a list keeps its filters even after a refusal, whose page
  // has the form's address and not the list's (013 FR-036, http.rs `sent_from`). Attributes, not properties:
  // a field named "action" hides the property.
  document.addEventListener("submit", (e) => {
    if (!location.search || e.target.getAttribute("method") !== "post" || e.submitter?.hasAttribute("formaction")) return;
    const to = new URL(e.target.getAttribute("action") || "", location.href);
    if (to.searchParams.has("sent_from")) return;
    to.searchParams.set("sent_from", new URLSearchParams(location.search).get("sent_from") || location.pathname + location.search);
    e.target.setAttribute("action", to.pathname + to.search);
  });

  // A [data-refresh] block (012 FR-047) asks htmx for a fresh copy every 5 minutes while the page is
  // visible, and when the person comes back to it after a minute away. Never while keyboard focus is
  // inside it, so a keyboard user does not lose their place; a clicked button does not hold it back.
  let fresh = Date.now();
  const refresh = (age) => {
    if (document.hidden || Date.now() - fresh < age || !window.htmx) return;
    document.querySelectorAll("[data-refresh]").forEach((el) => {
      if (el.querySelector(":focus-visible")) return;
      fresh = Date.now();
      htmx.trigger(el, "mb:refresh");
    });
  };
  if (document.querySelector("[data-refresh]")) {
    setInterval(() => refresh(300000), 30000);
    document.addEventListener("visibilitychange", () => refresh(60000));
    // An expired session answers with the sign-in page, which has no such block: swapping it would
    // leave the page blank. Reload instead, and the person sees where they are.
    document.addEventListener("htmx:beforeSwap", (e) => {
      const t = e.detail.target;
      // An error answer is not swapped anyway: the stale home stays.
      if (!e.detail.shouldSwap || !t.hasAttribute("data-refresh") || e.detail.serverResponse.includes(`id="${t.id}"`)) return;
      e.detail.shouldSwap = false;
      location.reload();
    });
  }
})();
