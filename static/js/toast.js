/* Manbitna toast island (feature 009 T053, component #34). No dependencies, no hard-coded words.
   Listens for the `toast` event, which htmx fires for a response header such as
     HX-Trigger: {"toast":{"message":"أُرسل السجل","undo":{"label":"تراجع","url":"/…","method":"post"}}}
   (the same words come from the server's catalog) and renders one toast at a time into the
   aria-live="polite" region #mb-toasts. It hides after 4 s, or 8 s when it has an action, and
   pauses while hovered or focused. A client-side action may pass `undo.run` (a function) in a
   CustomEvent detail. Elements with data-toast="…" (and optional data-toast-undo="label") raise
   the same event on click (a demo hook; window.mbToast(detail) is the programmatic entry point,
   used by the attendance island). */
(() => {
  if (window.mbToast) return; // a swapped list can bring its script tag again
  let timer = 0;
  let left = 0;
  let started = 0;
  let el = null;

  const region = () => document.getElementById("mb-toasts");
  const hide = () => {
    clearTimeout(timer);
    el?.remove();
    el = null;
  };
  const run = (ms) => {
    clearTimeout(timer);
    left = ms;
    started = Date.now();
    timer = setTimeout(hide, ms);
  };
  const pause = () => {
    clearTimeout(timer);
    left -= Date.now() - started;
  };
  const resume = () => el && run(Math.max(left, 1000));

  const show = (detail) => {
    const d = typeof detail === "string" ? { message: detail } : detail || {};
    const host = region();
    const text = d.message || d.value;
    if (!host || !text) return;
    hide();
    el = document.createElement("div");
    el.className = "toast";
    const p = document.createElement("span");
    p.className = "toast-text";
    p.textContent = text;
    el.append(p);
    const undo = d.undo;
    if (undo && undo.label) {
      const b = document.createElement("button");
      b.type = "button";
      b.className = "toast-undo";
      b.textContent = undo.label;
      b.addEventListener("click", () => {
        hide();
        if (typeof undo.run === "function") undo.run();
        else if (undo.url && window.htmx)
          window.htmx.ajax(undo.method || "POST", undo.url, { swap: "none" });
        else if (undo.url) fetch(undo.url, { method: undo.method || "POST", credentials: "same-origin" });
      });
      el.append(b);
    }
    el.addEventListener("mouseenter", pause);
    el.addEventListener("mouseleave", resume);
    el.addEventListener("focusin", pause);
    el.addEventListener("focusout", resume);
    host.replaceChildren(el);
    if (d.errorCode) window.mbReportFeedback?.(d.errorCode, "toast", { requestId: d.requestId });
    run(undo && undo.label ? 8000 : 4000);
  };

  document.addEventListener("toast", (e) => show(e.detail));
  document.addEventListener("click", (e) => {
    const t = e.target.closest?.("[data-toast]");
    if (t) show({ message: t.dataset.toast, undo: { label: t.dataset.toastUndo } });
  });
  window.mbToast = show;
})();
