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
  const gate = (area) => {
    const ok = area.closest("dialog")?.querySelector("[data-confirm]");
    if (ok) ok.disabled = area.value.trim().length < 3;
  };
  const init = (root) => {
    root.querySelectorAll("[data-reason]").forEach(gate);
    root.querySelectorAll('.tab[aria-selected="true"]').forEach((t) =>
      t.scrollIntoView({ inline: "center", block: "nearest" }),
    );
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
    const sheet = open && document.getElementById(open.dataset.callOpen ?? open.dataset.sheetOpen);
    if (sheet?.showModal) {
      e.preventDefault();
      sheet.showModal();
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
    (e) =>
      e.target.querySelectorAll?.("[data-reason]").forEach((a) => {
        a.value = "";
        gate(a);
      }),
    true,
  );
  document.addEventListener("htmx:afterSwap", (e) => init(e.target));
  init(document);
})();
