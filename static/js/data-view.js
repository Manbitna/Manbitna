/* The one data view (046 FR-004, 013, 016, 017, 021, 022). Every behaviour is an enhancement:
   selection bar and «تحديد الكل», «عرض المزيد» in place, filters applied on change when they are in
   the bar, the views' fades, the ⋯ menu beside its button. No strings: the page carries them. */
(() => {
  const one = (root, q) => root.querySelector(q);
  const all = (root, q) => [...root.querySelectorAll(q)];
  const boxes = (dv) => all(dv, "tbody .dv-ck input");
  const inBar = (dv) => !one(dv, ".dv-fbtn")?.offsetParent;

  const digits = (dv, n) => new Intl.NumberFormat(/[٠-٩]/.test(dv.dataset.total) ? "ar-u-nu-arab" : "en-u-nu-latn").format(n);

  const sync = (dv) => {
    const bulk = one(dv, ".dv-bulk");
    if (!bulk) return;
    const rows = boxes(dv), ticked = rows.filter((b) => b.checked).length;
    const every = bulk.elements.all.value === "1";
    const more = !!one(dv, "[data-next]");
    dv.toggleAttribute("data-selecting", ticked > 0 || !!one(dv, ".dv-pick")?.checked);
    one(bulk, "b").textContent = one(bulk, "b").dataset.selected + " " + (every ? dv.dataset.total : digits(dv, ticked));
    one(bulk, "[data-all]").hidden = every || !more || !ticked || ticked < rows.length;
    all(bulk, "[type=submit]").forEach((b) => (b.disabled = !ticked && !every));
    const page = one(dv, "[data-page]");
    if (page) page.checked = ticked > 0 && ticked === rows.length;
  };
  const tick = (dv, on) => {
    boxes(dv).forEach((b) => (b.checked = on));
    one(dv, ".dv-bulk").elements.all.value = "";
  };

  const edges = (row) => {
    const at = Math.abs(row.scrollLeft), most = row.scrollWidth - row.clientWidth;
    row.parentElement.toggleAttribute("data-s", at > 4);
    row.parentElement.toggleAttribute("data-e", at < most - 4);
  };
  const init = () =>
    all(document, "[data-dv]").forEach((dv) => {
      dv.setAttribute("data-js", "");
      const views = one(dv, ".dv-views");
      if (views) {
        // Not scrollIntoView: it also moves where the first Tab lands, past the skip link.
        const now = one(views, "[aria-current]")?.getBoundingClientRect(), box = views.getBoundingClientRect();
        if (now) views.scrollLeft += now.left < box.left ? now.left - box.left : Math.max(0, now.right - box.right);
        views.onscroll = () => edges(views);
        edges(views);
      }
      sync(dv);
    });

  document.addEventListener("change", async (e) => {
    const dv = e.target.closest("[data-dv]");
    if (!dv) return;
    const t = e.target;
    if (t.closest(".dv-cols")) return sample(t.form);
    if (t.matches("select, [type=date]")) {
      if (inBar(dv)) return t.form.requestSubmit();
      // In the panel the choice waits for «عرض النتائج», which says how many it would show.
      const apply = one(dv, ".dv-apply");
      const query = new URLSearchParams(new FormData(t.form));
      const answer = await fetch(t.form.action + "?" + query, { headers: { "HX-Request": "true" } });
      const total = /data-total="([^"]*)"/.exec(await answer.text())?.[1];
      if (answer.ok && total) apply.textContent = apply.dataset.apply + " (" + total + ")";
      return;
    }
    if (!one(dv, ".dv-bulk")) return; // nothing to post to, so nothing to select
    if (t.matches("[data-page]")) tick(dv, t.checked);
    else if (t.matches("tbody .dv-ck input")) one(dv, ".dv-bulk").elements.all.value = "";
    else if (t.matches(".dv-pick") && !t.checked) tick(dv, false);
    sync(dv);
  });

  // 056 FR-019: print asks for the document's title. A bulk action (formaction) does not print.
  let titled = false;
  document.addEventListener("submit", (e) => {
    // 056 FR-016: a phone's document takes only the insurance choice of the phone layout.
    if (e.target.matches(".dv-bulk")) e.target.elements.layout.value = matchMedia("(max-width: 599px)").matches ? "compact" : "";
    if (titled || !e.target.matches(".dv-bulk") || e.submitter?.hasAttribute("formaction")) return;
    e.preventDefault();
    const dialog = one(e.target.parentElement, ".dv-title-dlg");
    const input = one(dialog, "input");
    input.value = dialog.dataset.usual;
    dialog.showModal();
    input.select();
  });
  const printTitled = (dialog) => {
    const input = one(dialog, "input");
    // Unchanged means the list's own document title.
    if (input.value === dialog.dataset.usual) input.value = "";
    titled = true;
    input.form.requestSubmit();
    titled = false;
    dialog.close();
  };
  document.addEventListener("close", (e) => e.target.matches?.(".dv-title-dlg") && (one(e.target, "input").value = ""), true);
  // 056: the picker's sample follows the draft; closing it any other way than Save discards it.
  const sample = (form) =>
    one(form, ".dv-sample").replaceChildren(
      ...[...form.querySelectorAll('[name="col"]:checked')].filter((box) => box.dataset.sample).flatMap((box) => {
        const value = document.createElement("bdi");
        value.textContent = box.dataset.sample;
        return [value, " "];
      }),
    );
  document.addEventListener("click", (e) => {
    const reset = e.target.closest?.('.dv-cols [name="reset"]');
    if (!reset) return;
    e.preventDefault();
    const recommended = [...reset.form.querySelectorAll('[name="rec"]')].map((input) => input.value);
    for (const box of reset.form.querySelectorAll('[name="col"]:not(:disabled)')) box.checked = recommended.includes(box.value);
    sample(reset.form);
  });
  document.addEventListener("toggle", (e) => {
    if (!e.target.matches?.(".dv-cols") || e.newState !== "closed") return;
    for (const form of e.target.querySelectorAll("form")) {
      // The «reset» button's name shadows `form.reset`.
      HTMLFormElement.prototype.reset.call(form);
      sample(form);
    }
  }, true);
  // A heading is a link; Space presses it as Enter does (056 FR-013).
  document.addEventListener("keydown", (e) => {
    if (e.key !== " " || !e.target.matches("a.dv-sort")) return;
    e.preventDefault();
    e.target.click();
  });
  document.addEventListener("keydown", (e) => {
    if (e.key !== "Enter" || !e.target.matches?.(".dv-title-dlg input")) return;
    e.preventDefault();
    printTitled(e.target.closest("dialog"));
  });
  document.addEventListener("click", (e) => {
    const dialog = e.target.closest?.(".dv-title-dlg");
    if (e.target.closest?.("[data-title-ok]")) printTitled(dialog);
    else if (e.target.closest?.("[data-title-cancel]")) dialog.close();
  });

  let held;
  document.addEventListener("pointerdown", (e) => {
    const row = e.target.closest(".dv-r"), dv = row?.closest("[data-dv]");
    if (!dv || e.pointerType === "mouse" || !one(dv, ".dv-picker")?.offsetParent) return;
    held = setTimeout(() => {
      held = 0;
      one(dv, ".dv-pick").checked = true;
      one(row, ".dv-ck input").checked = true;
      sync(dv);
    }, 500);
  });
  for (const end of ["pointerup", "pointercancel", "scroll"]) document.addEventListener(end, () => held && clearTimeout(held), true);

  document.addEventListener("click", async (e) => {
    const dv = e.target.closest("[data-dv]");
    if (!dv) return;
    const row = e.target.closest(".dv-r");
    // While selecting on a phone a tap ticks the row; the press that started it opens nothing.
    if (row && !e.target.closest(".dv-ck, .dv-end") && (held === 0 || (one(dv, ".dv-picker")?.offsetParent && dv.hasAttribute("data-selecting")))) {
      e.preventDefault();
      if (held === 0) return (held = undefined);
      const box = one(row, ".dv-ck input");
      box.checked = !box.checked;
      one(dv, ".dv-bulk").elements.all.value = "";
      return sync(dv);
    }
    const t = e.target.closest("button, a");
    if (!t) return;
    if (t.matches("[data-all]")) {
      one(dv, ".dv-bulk").elements.all.value = "1";
      sync(dv);
    } else if (t.matches("[data-unselect]")) {
      const pick = one(dv, ".dv-pick");
      if (pick) pick.checked = false;
      tick(dv, false);
      sync(dv);
    } else if (t.matches("[data-nav]")) {
      const views = one(dv, ".dv-views");
      views.scrollBy({ left: t.dataset.nav * views.clientWidth * 0.6, behavior: matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth" });
    } else if (t.matches("[data-next]")) {
      e.preventDefault();
      const answer = await fetch(t.href, { headers: { "HX-Request": "true" } }).catch(() => null);
      if (!answer?.ok) return (one(dv, ".dv-failed").hidden = false);
      const next = new DOMParser().parseFromString(await answer.text(), "text/html");
      const added = all(next, "tbody > tr");
      one(dv, "tbody").append(...added);
      const link = one(next, "[data-next]"), count = one(dv, "[data-count]");
      if (link) t.href = link.href;
      else t.remove();
      // The footer says how many are on the page: swap the first number of the server's line.
      count.textContent = count.textContent.replace(/[\d٠-٩]+/, digits(dv, boxes(dv).length));
      one(dv, ".dv-bulk") && (one(dv, ".dv-bulk").elements.all.value = "");
      sync(dv);
    }
  });

  // The ⋯ menu opens beside its button where there is room for that; on a phone it is a sheet.
  // `toggle` comes after the first paint, so the menu would flash in the middle: the frame after `beforetoggle` does not.
  document.addEventListener(
    "beforetoggle",
    (e) => {
      const menu = e.target;
      if (!menu.matches?.(".dv-menu:not(.dv-cols)") || e.newState !== "open" || innerWidth < 600) return;
      requestAnimationFrame(() => {
        const button = document.querySelector(`[popovertarget="${menu.id}"]`).getBoundingClientRect();
        const left = document.documentElement.dir === "rtl" ? button.left : button.right - menu.offsetWidth;
        const below = button.bottom + menu.offsetHeight + 8 < innerHeight;
        // A popover starts with inset 0, and in RTL its right edge would win over `left`.
        Object.assign(menu.style, { position: "fixed", margin: "0", inset: "auto", left: Math.max(8, left) + "px", top: (below ? button.bottom + 4 : button.top - menu.offsetHeight - 4) + "px" });
      });
    },
    true,
  );
  for (const gone of ["htmx:responseError", "htmx:sendError"])
    document.addEventListener(gone, (e) => {
      const failed = e.detail.elt.closest?.("[data-dv]")?.querySelector(".dv-failed");
      if (failed) failed.hidden = false;
    });
  // htmx drops letters typed while the results replace the bar: search again when the field moved on.
  document.addEventListener("htmx:beforeRequest", (e) => {
    const q = e.target.matches(".dv-bar") && e.target.elements.q;
    if (q) q.dataset.sent = q.value;
  });
  document.addEventListener("htmx:afterSettle", () => {
    init();
    all(document, ".dv-bar [data-sent]").forEach((q) => q.value !== q.dataset.sent && q.form.requestSubmit());
  });
  init();
})();
