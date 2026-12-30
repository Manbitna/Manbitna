// Feature 031: conversations island (in-memory draft isolation, reach preview,
// optimistic pending/retry with clientId, and manbitna.live.v1 WebSocket refresh).
(() => {
  const root = document.querySelector("[data-conv-root]");
  if (!root) return;

  const school = root.dataset.school || "";
  const role = root.dataset.role || "";
  const convId = root.dataset.convId || "list";
  const apiBase = root.dataset.apiBase || "";
  const liveUrl = root.dataset.liveUrl || "";
  const liveEnabled = root.dataset.liveEnabled === "1";

  // In-memory drafts isolated by school / role / conversation / visibility / target (FR-003, FR-009).
  const drafts = new Map();
  const draftKey = (vis, target) => [school, role, convId, vis, target || "root"].join("/");

  // Clear local state on page unload or visibility change after sign-out.
  const clearAll = () => drafts.clear();
  window.addEventListener("pagehide", clearAll);

  const applyHtml = (html, scrollMode = "keep") => {
    const doc = new DOMParser().parseFromString(html, "text/html");
    const nextInner = doc.querySelector(".conv-inner");
    const curInner = root.querySelector(".conv-inner");
    if (nextInner && curInner) {
      const stream = root.querySelector(".conv-stream");
      const prevTop = stream ? stream.scrollTop : 0;
      const nearBottom =
        stream &&
        stream.scrollHeight - stream.scrollTop - stream.clientHeight < 120;
      curInner.innerHTML = nextInner.innerHTML;
      if (stream) {
        if (scrollMode === "bottom" || (scrollMode === "if-near-bottom" && nearBottom)) {
          stream.scrollTop = stream.scrollHeight;
        } else {
          stream.scrollTop = prevTop;
        }
      }
    }
    const nextNav = doc.querySelector(".conv-nav");
    const curNav = root.querySelector(".conv-nav");
    if (nextNav && curNav) curNav.innerHTML = nextNav.innerHTML;
    const nextBar = doc.querySelector(".conv-bar");
    const curBar = root.querySelector(".conv-bar");
    if (nextBar && curBar) curBar.innerHTML = nextBar.innerHTML;
    const nextRoot = doc.querySelector("[data-conv-root]");
    if (nextRoot?.dataset.lastChangePos) {
      root.dataset.lastChangePos = nextRoot.dataset.lastChangePos;
    }
  };

  // Progressive enhancement: submit vote, post, mute, report, and moderation forms in place
  // so liking/voting/sending never flickers or reloads the whole page.
  root.addEventListener("submit", async (ev) => {
    const form = ev.target;
    if (!(form instanceof HTMLFormElement) || form.method.toLowerCase() !== "post") return;
    if (form.matches("[data-conv-create-form]")) return;
    // Not `form.action`: the moderation forms have an input of that name.
    const action = form.getAttribute("action") || "";
    if (!/\/(vote|posts|me|actions|reports)$/.test(action)) return;

    ev.preventDefault();
    const isPost = action.endsWith("/posts");
    const isComposer = form.matches("[data-conv-composer-form]");
    const body = new URLSearchParams(new FormData(form));
    const submitBtn = form.querySelector("button[type=submit], button:not([type])");
    if (submitBtn) submitBtn.disabled = true;

    try {
      const res = await fetch(action, {
        method: "POST",
        body,
        headers: { Accept: "text/html" },
        redirect: "follow",
      });
      if (res.status === 401 || res.status === 403 || res.status === 404) {
        clearAll();
        window.location.reload();
        return;
      }
      if (res.ok) {
        applyHtml(await res.text(), isPost ? "bottom" : "keep");
        if (isComposer) {
          const ta = form.querySelector("[data-conv-draft]");
          const cid = form.querySelector("[data-client-id]");
          const parentIn = form.querySelector("[data-parent-input]");
          const quoteIn = form.querySelector("[data-quote-input]");
          const banner = root.querySelector("[data-reply-banner]");
          if (ta) {
            ta.value = "";
            ta.focus();
          }
          if (parentIn) parentIn.value = "";
          if (quoteIn) quoteIn.value = "";
          if (banner) banner.hidden = true;
          if (cid && crypto.randomUUID) cid.value = crypto.randomUUID();
          drafts.delete(draftKey(form.dataset.visibility || "public", "root"));
        } else {
          const dlg = form.closest("dialog");
          if (dlg && dlg.open) {
            form.reset();
            dlg.close();
          }
          const menu = form.closest("details.conv-menu");
          if (menu) menu.removeAttribute("open");
        }
      }
    } catch (_) {
    } finally {
      if (submitBtn) submitBtn.disabled = false;
    }
  });

  // Auto-scroll group chat to bottom on initial load and after sending a message.
  const streamEl = root.querySelector(".conv-stream");
  if (streamEl && (streamEl.classList.contains("is-chat") || sessionStorage.getItem("conv-scroll-bottom") === convId)) {
    streamEl.scrollTop = streamEl.scrollHeight;
    sessionStorage.removeItem("conv-scroll-bottom");
  }

  // Smooth jump & brief highlight when clicking a quoted message preview.
  root.addEventListener("click", (ev) => {
    const jump = ev.target.closest("[data-jump-post]");
    if (!jump) return;
    const pid = jump.dataset.jumpPost;
    const target = pid && document.getElementById(`post-${pid}`);
    if (!target) return;
    ev.preventDefault();
    target.scrollIntoView({ behavior: "smooth", block: "center" });
    target.classList.add("conv-highlight");
    setTimeout(() => target.classList.remove("conv-highlight"), 1500);
  });

  // Flip overflow menu upward or inward when near the bottom composer or stream edge.
  root.addEventListener(
    "toggle",
    (ev) => {
      const menu = ev.target;
      if (!(menu instanceof HTMLDetailsElement) || !menu.classList.contains("conv-menu") || !menu.open) return;
      const pop = menu.querySelector(".conv-menu-pop");
      if (!pop) return;
      pop.classList.remove("flip-up", "align-start");
      const bounds = (root.querySelector(".conv-stream") || root).getBoundingClientRect();
      const rect = pop.getBoundingClientRect();
      if (rect.bottom > bounds.bottom - 8 && rect.top - rect.height > bounds.top) {
        pop.classList.add("flip-up");
      }
      const after = pop.getBoundingClientRect();
      if (after.right > bounds.right - 8 || after.left < bounds.left + 8) {
        pop.classList.add("align-start");
      }
    },
    true,
  );

  // Close overflow menus on outside click, Escape, or when opening another menu.
  document.addEventListener("click", (ev) => {
    const clickedMenu = ev.target.closest(".conv-menu");
    document.querySelectorAll(".conv-menu[open]").forEach((menu) => {
      if (menu !== clickedMenu) menu.removeAttribute("open");
    });
  });
  document.addEventListener("keydown", (ev) => {
    if (ev.key === "Escape") {
      document
        .querySelectorAll(".conv-menu[open]")
        .forEach((menu) => menu.removeAttribute("open"));
    }
  });

  // 054: the picker arrives already open (it works without script); here it becomes modal.
  const auto = root.querySelector("dialog[data-autoopen]") || document.querySelector("dialog[data-autoopen]");
  if (auto && typeof auto.showModal === "function") {
    auto.close();
    auto.showModal();
  }

  // Dialog opener buttons.
  document.addEventListener("click", (ev) => {
    const opener = ev.target.closest("[data-open-dialog]");
    if (opener) {
      const dlg = document.getElementById(opener.dataset.openDialog);
      // One dialog at a time: the group form replaces the new-message list.
      const from = opener.closest("dialog");
      if (from) from.close();
      if (dlg && typeof dlg.showModal === "function") dlg.showModal();
    }
  });

  // Live deduplicated reach preview for room creation form.
  const createForm = root.querySelector("[data-conv-create-form]");
  if (createForm) {
    const reachEl = createForm.querySelector("[data-preview-reach]");
    const tokenEl = createForm.querySelector("[data-preview-token]");
    const refreshPreview = async () => {
      const fd = new FormData(createForm);
      const segments = [];
      if (fd.get("seg_all_staff")) segments.push({ kind: "all_staff" });
      if (fd.get("seg_teachers_only")) segments.push({ kind: "teachers_only" });
      for (const gid of fd.getAll("seg_group_teachers")) {
        segments.push({ kind: "group_teachers", groupId: gid });
      }
      for (const gid of fd.getAll("seg_group_guardians")) {
        segments.push({ kind: "group_guardians", groupId: gid });
      }
      for (const mid of fd.getAll("seg_committee")) {
        segments.push({ kind: "committee_member", membershipId: mid });
      }
      if (!segments.length) {
        if (reachEl) reachEl.textContent = "0";
        if (tokenEl) tokenEl.value = "";
        return;
      }
      try {
        const res = await fetch(`${apiBase}/preview`, {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ segments }),
        });
        if (!res.ok) return;
        const data = await res.json();
        if (reachEl) reachEl.textContent = String(data.uniqueReach ?? 0);
        if (tokenEl) tokenEl.value = data.previewToken || "";
      } catch (_) {}
    };
    // 054 FR-024: «all staff» covers every name under it; what is chosen shows as removable chips.
    const chips = createForm.querySelector("[data-audience-chips]");
    const syncAudience = () => {
      const all = createForm.querySelector('[name="seg_all_staff"]');
      createForm.querySelectorAll('[name="seg_committee"], [name="seg_teachers_only"]').forEach((box) => {
        if (all && all.checked) box.checked = false;
        box.disabled = !!(all && all.checked);
      });
      if (!chips) return;
      chips.replaceChildren(
        ...[...createForm.querySelectorAll('input[name^="seg_"]:checked')].map((box) => {
          const chip = document.createElement("button");
          chip.type = "button";
          chip.className = "conv-chip";
          chip.textContent = `${box.closest("label").querySelector(".check-label").textContent.trim()} ×`;
          chip.addEventListener("click", () => {
            box.checked = false;
            box.dispatchEvent(new Event("change", { bubbles: true }));
          });
          return chip;
        })
      );
    };
    createForm.addEventListener("change", syncAudience);
    createForm.addEventListener("change", refreshPreview);
  }

  // Composer draft isolation + reply/quote targeting.
  const composer = root.querySelector("[data-conv-composer-form]");
  if (composer) {
    // A draft given by the link is shown once: a reload after sending must not offer it again.
    const here = new URL(window.location.href);
    if (here.searchParams.has("draft")) {
      here.searchParams.delete("draft");
      window.history.replaceState(window.history.state, "", here);
    }
    const ta = composer.querySelector("[data-conv-draft]");
    const parentIn = composer.querySelector("[data-parent-input]");
    const quoteIn = composer.querySelector("[data-quote-input]");
    const banner = root.querySelector("[data-reply-banner]");
    const who = root.querySelector("[data-reply-who]");
    const vis = composer.dataset.visibility || "public";
    let currentTarget = "root";

    const switchTarget = (nextId, kind, label) => {
      if (ta) drafts.set(draftKey(vis, currentTarget), ta.value);
      currentTarget = nextId || "root";
      if (parentIn) parentIn.value = kind === "reply" ? nextId : "";
      if (quoteIn) quoteIn.value = kind === "quote" ? nextId : "";
      if (banner) banner.hidden = !nextId;
      if (who) who.textContent = label || "";
      if (ta) {
        ta.value = drafts.get(draftKey(vis, currentTarget)) || "";
        ta.focus();
      }
    };

    if (ta) {
      composer.addEventListener("submit", () => {
        try {
          sessionStorage.setItem("conv-scroll-bottom", convId);
        } catch (_) {}
      });
      ta.addEventListener("input", () => drafts.set(draftKey(vis, currentTarget), ta.value));
      ta.addEventListener("keydown", (ev) => {
        if (
          ev.key === "Enter" &&
          !ev.shiftKey &&
          !ev.isComposing &&
          !window.matchMedia("(pointer: coarse)").matches
        ) {
          ev.preventDefault();
          if (ta.value.trim()) composer.requestSubmit();
        }
      });
    }

    root.addEventListener("click", (ev) => {
      const r = ev.target.closest("[data-reply-target]");
      if (r) return switchTarget(r.dataset.replyTarget, "reply", r.dataset.replyLabel);
      const q = ev.target.closest("[data-quote-target]");
      if (q) return switchTarget(q.dataset.quoteTarget, "quote", q.dataset.replyLabel);
      if (ev.target.closest("[data-reply-clear]")) return switchTarget("", "", "");
    });
  }

  // Also isolate private notice reply draft on notice detail pages.
  const noticePrivateTa = document.getElementById("notice-reply");
  if (noticePrivateTa) {
    noticePrivateTa.addEventListener("input", () =>
      drafts.set(draftKey("private", "notice"), noticePrivateTa.value),
    );
  }

  // Live WebSocket wake client (manbitna.live.v1): generic refresh signals only.
  if (liveEnabled && liveUrl && typeof WebSocket !== "undefined") {
    let ws = null;
    let backoffMs = 1000;
    let pendingRefresh = false;
    let syncing = false;
    const statusEl = root.querySelector("[data-live-status]");

    const syncNow = async () => {
      if (syncing) return;
      syncing = true;
      try {
        const res = await fetch(window.location.href, {
          cache: "no-store",
          headers: { Accept: "text/html" },
        });
        if (res.status === 401 || res.status === 403 || res.status === 404) {
          clearAll();
          window.location.reload();
          return;
        }
        if (res.ok) {
          applyHtml(await res.text(), "if-near-bottom");
        }
      } catch (_) {
      } finally {
        syncing = false;
        if (pendingRefresh) {
          pendingRefresh = false;
          syncNow();
        }
      }
    };

    const connect = () => {
      if (document.hidden) return;
      const proto = window.location.protocol === "https:" ? "wss:" : "ws:";
      try {
        ws = new WebSocket(`${proto}//${window.location.host}${liveUrl}`, ["manbitna.live.v1"]);
      } catch (_) {
        return;
      }
      ws.onopen = () => {
        backoffMs = 1000;
      };
      ws.onmessage = (ev) => {
        try {
          const msg = JSON.parse(ev.data);
          if (msg && (msg.type === "refresh" || msg.type === "ready")) {
            if (syncing) pendingRefresh = true;
            else syncNow();
          }
        } catch (_) {}
      };
      ws.onclose = () => {
        ws = null;
        if (document.hidden) return;
        const jitter = Math.floor(Math.random() * 500);
        setTimeout(connect, Math.min(60000, backoffMs) + jitter);
        backoffMs = Math.min(60000, backoffMs * 2);
      };
      ws.onerror = () => {
        if (statusEl) statusEl.dataset.state = "offline";
      };
    };

    document.addEventListener("visibilitychange", () => {
      if (document.hidden) {
        if (ws) ws.close();
      } else {
        connect();
        syncNow();
      }
    });
    connect();
  }
})();
