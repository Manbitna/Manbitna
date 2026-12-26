(() => {
  const form = document.querySelector("[data-voice-setup]");
  if (form) {
    const roster = form.querySelector("[data-voice-roster]");
    const sheet = form.closest("[data-voice-back]");
    sheet?.addEventListener("close", () => location.assign(sheet.dataset.voiceBack));
    if (roster) {
      const searchGroup = roster.querySelector("[data-voice-search]");
      const search = searchGroup.querySelector("input");
      const count = form.querySelector("[data-voice-count]");
      const output = count.querySelector("output");
      const format = new Intl.NumberFormat(document.documentElement.lang, { numberingSystem: count.dataset.digits });
      const field = (text) => text.normalize("NFKD").replace(/\p{M}/gu, "").replace(/ى/g, "ي").toLowerCase().trim();
      const names = Array.from(roster.querySelectorAll("[data-voice-pupil]"), (row) => ({
        row,
        label: field(row.textContent),
        check: row.querySelector("input"),
      }));
      const start = form.querySelector('button[type="submit"]');
      const noMatch = roster.querySelector("[data-voice-no-match]");
      const render = () => {
        const whole = form.elements.audience.value === "whole";
        const query = field(search.value);
        let picked = 0;
        let found = false;
        roster.hidden = whole;
        names.forEach(({ row, label, check }) => {
          check.disabled = whole;
          row.hidden = !label.includes(query);
          picked += Number(check.checked);
          found ||= !row.hidden;
        });
        noMatch.hidden = found;
        output.value = format.format(whole ? names.length : picked);
        start.disabled = !whole && picked === 0;
      };
      searchGroup.hidden = false;
      count.hidden = false;
      form.addEventListener("change", render);
      search.addEventListener("input", render);
      render();
    }
  }

  let room = document.getElementById("voice-session");
  if (!room || room.dataset.ended === "true" || room.dataset.takeover === "true") return;
  let sending = false;
  let active = false;
  let timer;
  document.addEventListener("submit", (event) => {
    if (room.contains(event.target) && event.target.method === "post") sending = true;
  });
  window.addEventListener("pageshow", () => { sending = false; });
  const locateFocus = (previous, next) => {
    const focused = document.activeElement;
    if (!previous.contains(focused)) return null;
    const pupil = focused.form?.elements.pupil?.value;
    return Array.from(next.querySelectorAll("a[href],button")).find((item) =>
      focused.tagName === item.tagName
      && focused.getAttribute("href") === item.getAttribute("href")
      && focused.name === item.name
      && focused.value === item.value
      && pupil === item.form?.elements.pupil?.value);
  };
  const refresh = async () => {
    clearTimeout(timer);
    if (active || sending || document.hidden || room.dataset.ended === "true") return;
    if (room.querySelector("dialog[open],dialog:target")) {
      timer = setTimeout(refresh, 8000);
      return;
    }
    active = true;
    const url = new URL(room.dataset.voiceRefresh, location.href);
    let nextDelay = 8000;
    try {
      if (url.origin !== location.origin) return;
      const response = await fetch(url, { cache: "no-store", mode: "same-origin" });
      if ([401, 403, 404].includes(response.status) || response.redirected) {
        location.reload();
        return;
      }
      if (!response.ok) throw new Error("Status unavailable");
      const documentCopy = new DOMParser().parseFromString(await response.text(), "text/html");
      const next = documentCopy.getElementById("voice-session");
      if (!sending && next && !room.querySelector("dialog[open],dialog:target") && !next.isEqualNode(room)) {
        const hadFocus = room.contains(document.activeElement);
        const focus = locateFocus(room, next);
        room.replaceWith(next);
        room = next;
        if (hadFocus) (focus || document.getElementById("main"))?.focus({ preventScroll: true });
      }
    } catch {
      nextDelay = 15000;
    } finally {
      active = false;
      if (!document.hidden && !sending && room.dataset.ended !== "true") timer = setTimeout(refresh, nextDelay);
    }
  };
  document.addEventListener("visibilitychange", () => {
    if (document.hidden) clearTimeout(timer);
    else refresh();
  });
  timer = setTimeout(refresh, 8000);
})();
