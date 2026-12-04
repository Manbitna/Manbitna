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
   - a filter form (form[data-filter-form], feature 002) submits when a select or radio changes, but
     only when htmx is not on the page: with htmx the form's own hx-trigger reloads the rows;
   - the selected tab is scrolled into view. */
(() => {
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
    const gone = t.closest?.("[data-dismiss]");
    if (gone) gone.closest(gone.dataset.dismiss)?.remove();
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
    if (e.detail.xhr.status === 422 && e.detail.target.closest("[data-person-editor]")) {
      e.detail.shouldSwap = true;
      e.detail.isError = false;
    }
  });
  document.addEventListener("htmx:beforeRequest", (e) => {
    if (e.detail.elt.matches("[data-person-edit]")) {
      const d = document.querySelector("dialog[data-person-editor]");
      if (d) openers.set(d, e.detail.elt);
    }
  });
  document.addEventListener("htmx:afterSwap", (e) => {
    init(e.target);
    const d = e.target.closest("dialog[data-person-editor]");
    if (d) modal(d);
  });
  init(document);
})();
