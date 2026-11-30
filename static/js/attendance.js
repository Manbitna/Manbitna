/* Manbitna attendance island (feature 009 T049, component #14). No dependencies, no words.
   The control is a radio group and works without this file, except for two things a radio
   cannot do by itself:
   - tapping the selected mark again clears it back to unmarked (a `change` event is fired so
     htmx, or the offline queue of feature 004, sees the change);
   - the register action "الباقون حاضرون" ([data-attendance-rest]) sets every unmarked,
     enabled row of its form to present and offers an undo through toast.js (window.mbToast). */
(() => {
  const changed = (r) => r.dispatchEvent(new Event("change", { bubbles: true }));
  const remember = (e) => {
    const r = e.target.closest?.(".att-seg")?.querySelector("input");
    if (r) r.dataset.was = String(r.checked);
  };
  document.addEventListener("pointerdown", remember);
  document.addEventListener("keydown", (e) => e.key === " " && remember(e));
  document.addEventListener("click", (e) => {
    const r = e.target;
    if (r.matches?.(".att-seg input")) {
      if (r.dataset.was === "true") {
        r.checked = false;
        changed(r);
      }
      delete r.dataset.was;
      return;
    }
    const b = r.closest?.("[data-attendance-rest]");
    if (!b) return;
    const set = [];
    (b.closest("form") || document).querySelectorAll(".att:not(:disabled)").forEach((row) => {
      const p = row.querySelector('input[value="present"]');
      if (p && !row.querySelector("input:checked")) {
        p.checked = true;
        changed(p);
        set.push(p);
      }
    });
    if (!set.length) return;
    window.mbToast?.({
      message: b.dataset.done,
      undo: {
        label: b.dataset.undo,
        run: () =>
          set.forEach((p) => {
            p.checked = false;
            changed(p);
          }),
      },
    });
  });
})();
