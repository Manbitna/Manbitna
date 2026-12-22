/* Manbitna UI helpers (feature 009 T053, T037). No dependencies, no strings: every word comes
   from the server-rendered markup. Native <dialog> does the real work (focus trap, Escape, focus
   returning to the trigger); this island adds only what it cannot:
   - the reason gate: a confirm button marked data-confirm stays disabled until the dialog's
     [data-reason] text area holds 3 characters (the server enforces it again);
   - invoker fallback: command="show-modal" / "close" with commandfor for browsers without it;
   - sheets close on a backdrop tap; [data-dismiss] removes its closest matching ancestor;
   - the call sheet (feature 002): a link to a sheet's anchor ([data-call-open]) opens it as a modal,
     and [data-sheet-close] closes it; without JavaScript the link is followed and the :target rule
     of students.css shows the sheet; [data-sheet-open] does the same for the bottom bar's "more"
     (feature 001 FR-012), kept apart so that no page mistakes it for a call action;
   - the needs-attention list (027 FR-030): [data-attention-toggle] shows the cards past the fifth in place;
   - a filter form (form[data-filter-form], feature 002) submits when a select or radio changes, but
     only when htmx is not on the page: with htmx the form's own hx-trigger reloads the rows;
   - the selected tab is scrolled into view;
   - a failed write of an enhanced form (015 FR-002): the form keeps what was typed, a notice from the
     shell's <template id="form-failure"> says whether the write was refused (4xx: not saved) or could
     not be confirmed (5xx, lost connection, timeout: check first), and a tap, never the script, sends
     it again. */
(() => {
  // Only the home and account load install.js. Keep the same platform gate on the rail.
  if (document.querySelector('[data-install-rail], [data-school-install]') &&
      /^(Win|Mac)/.test(navigator.platform) && !/Android|iPhone|iPad|iPod/.test(navigator.userAgent) &&
      !(navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1)) {
    document.documentElement.setAttribute('data-install-desktop', '');
    window.addEventListener('appinstalled', () => document.documentElement.removeAttribute('data-install-desktop'));
  }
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
  const init = (root) => {
    root.querySelectorAll("dialog.sheet[open], dialog.sheet:target").forEach((d) =>
      modal(d, document.querySelector(`[href="#${CSS.escape(d.id)}"]`)),
    );
    root.querySelectorAll("[data-reason]").forEach(gate);
    root.querySelectorAll('.tab[aria-selected="true"]').forEach((t) =>
      t.scrollIntoView({ inline: "center", block: "nearest" }),
    );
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
    const open = t.closest?.("[data-call-open],[data-sheet-open]");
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
    if (e.detail.elt.matches("[data-person-edit]")) {
      const d = document.querySelector("dialog[data-person-editor]");
      if (d) openers.set(d, e.detail.elt);
    }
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
    init(e.target);
    const d = e.target.closest("dialog[data-person-editor]");
    if (d) modal(d);
  });
  init(document);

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
