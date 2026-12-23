/* The Spotlight palette (044 FR-001 to FR-004). No strings: every word is in the server's markup.
   ui.js loads this on first use. The shell's search link opens a native <dialog> (focus trap and focus return come with it); the
   rows are the search page's, fetched as a fragment. Only the latest request draws. */
(() => {
  const box = document.getElementById("spotlight");
  const input = box.querySelector("input");
  const list = box.querySelector("[data-results]");
  const status = box.querySelector("[role=status]");
  const base = box.dataset.href;
  const field = input.parentElement;
  document.head.append(Object.assign(document.createElement("link"), { rel: "stylesheet", href: "/css/spotlight.css" }));
  const phone = matchMedia("(max-width: 599px)");
  let timer, running, at = 0, steps = [];

  const rows = () => [...list.querySelectorAll(".spotlight-row")];
  const select = (i) => {
    const all = rows();
    at = all.length ? (i + all.length) % all.length : 0;
    all.forEach((r, j) => r.setAttribute("aria-selected", j === at));
    if (all[at]) {
      input.setAttribute("aria-activedescendant", all[at].id);
      all[at].scrollIntoView({ block: "nearest" });
    } else input.removeAttribute("aria-activedescendant");
  };
  const show = (name) => {
    list.replaceChildren(box.querySelector(`template[data-${name}]`).content.cloneNode(true));
    status.textContent = list.textContent.trim();
  };
  // The task or record being browsed, as a removable choice in the field (FR-011).
  const choice = () => {
    field.querySelector(".spotlight-choice")?.remove();
    const label = steps.at(-1)?.label;
    if (!label || !phone.matches) return;
    const chip = document.createElement("button");
    chip.type = "button";
    chip.className = "xs-chip spotlight-choice";
    chip.dataset.unwind = "";
    chip.textContent = `${label} ×`;
    input.before(chip);
  };
  const url = () => {
    const u = new URL(steps.at(-1)?.path || base, location.href);
    const q = input.value.trim();
    if (q) u.searchParams.set("q", q);
    const pupil = location.pathname.match(/\/(?:students|child)\/([0-9a-f-]{36})/);
    if (pupil) u.searchParams.set("student", pupil[1]);
    return u;
  };
  const load = async () => {
    choice();
    running?.abort();
    const mine = (running = new AbortController());
    try {
      const reply = await fetch(url(), { headers: { "x-fragment": "1" }, signal: mine.signal, redirect: "error" });
      if (!reply.ok) throw new Error(reply.status);
      const html = await reply.text();
      if (mine !== running) return;
      list.innerHTML = html;
      status.textContent = list.firstElementChild?.dataset.count || "";
      select(0);
    } catch {
      if (mine === running && !mine.signal.aborted) show(navigator.onLine ? "failed" : "offline");
    }
  };
  const later = () => {
    clearTimeout(timer);
    running?.abort();
    // Records come from two characters after a pause; tasks and pages from the first (FR-004).
    timer = setTimeout(load, input.value.trim().length > 1 ? 300 : 80);
  };
  const open = () => {
    if (box.open) return input.focus();
    steps = [];
    input.value = "";
    list.replaceChildren();
    box.showModal();
    input.focus();
    load();
  };
  const back = () => {
    if (steps.length) {
      steps.pop();
      load();
      input.focus();
    } else box.close();
  };

  document.addEventListener("click", (e) => {
    const trigger = e.target.closest(`[data-spotlight],a[href="${base}"]`);
    if (trigger && !(e.metaKey || e.ctrlKey || e.shiftKey)) {
      e.preventDefault();
      trigger.closest("dialog")?.close();
      open();
    }
  });
  document.addEventListener("keydown", (e) => {
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
      e.preventDefault();
      open();
    }
  });
  input.addEventListener("input", later);
  input.addEventListener("keydown", (e) => {
    if (e.isComposing) return;
    const row = rows()[at];
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      select(at + (e.key === "ArrowDown" ? 1 : -1));
    } else if (e.key === "Enter") {
      e.preventDefault();
      row?.querySelector(".spotlight-hit").click();
    } else if (e.key === "Tab" && !e.shiftKey && row?.querySelector(".spotlight-browse")) {
      e.preventDefault();
      row.querySelector(".spotlight-browse").click();
    }
  });
  list.addEventListener("click", (e) => {
    const link = e.target.closest("a");
    if (e.target.closest("[data-retry]")) return load();
    if (!link || e.metaKey || e.ctrlKey) return;
    // A dated answer holds until the school's midnight: past it, a row asks again rather than opens (FR-013).
    const answer = list.firstElementChild?.dataset;
    if (link.matches(".spotlight-hit") && answer?.validUntil && Date.now() > Date.parse(answer.validUntil)) {
      e.preventDefault();
      status.textContent = answer.stale;
      return load();
    }
    const to = new URL(link.href);
    if (to.pathname !== new URL(base, location.href).pathname) return;
    e.preventDefault();
    if ("back" in link.dataset) return back();
    // A spelling or a chip puts its whole query in the field; the server reads it again.
    if ("q" in link.dataset) input.value = link.dataset.q;
    else {
      // «عرض الكل» keeps the query; choosing a task or browsing a record starts its own.
      if (!to.searchParams.has("all")) input.value = "";
      to.searchParams.delete("q");
      // «عرض الكل» is the same step, not a choice.
      const label = to.searchParams.has("all") ? "" : (link.closest(".spotlight-row") || link).querySelector(".row-primary")?.textContent;
      steps.push({ path: to.pathname + to.search, label });
    }
    input.focus();
    load();
  });
  box.addEventListener("cancel", (e) => {
    if (steps.length) {
      e.preventDefault();
      back();
    }
  });
  box.querySelector("[data-clear]").addEventListener("click", () => {
    input.value = "";
    input.focus();
    load();
  });
  // The chosen chip steps back; the close button always closes (FR-002).
  field.addEventListener("click", (e) => {
    if (e.target.closest(".spotlight-choice")) back();
    else if (e.target.closest("[data-unwind]")) box.close();
  });
  // Phones (FR-002, FR-003): a drag puts the keyboard away once, and only a tap brings it back; with it
  // away, a pull down at the top closes, as does a tap on empty space.
  let from = null;
  list.addEventListener("touchstart", (e) => {
    from = document.activeElement !== input && list.scrollTop <= 0 ? e.touches[0].clientY : null;
  }, { passive: true });
  list.addEventListener("touchmove", (e) => {
    if (document.activeElement === input) input.blur();
    else if (from !== null && e.touches[0].clientY - from > 90) {
      from = null;
      box.close();
    }
  }, { passive: true });
  list.addEventListener("click", (e) => {
    if (phone.matches && !e.target.closest("a,button,[role=row],ul")) box.close();
  });
  // The keyboard covers a fixed sheet on iOS: lift it by what is hidden.
  visualViewport?.addEventListener("resize", () => box.style.setProperty("--keyboard", `${Math.max(0, innerHeight - visualViewport.height)}px`));
  addEventListener("online", () => box.open && load());
  open();
})();
