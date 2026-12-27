/* Invite from anywhere (055). The invite link swaps the form into #invite-slot and this shows it as a
   modal; after a send, resend or cancel (the `invite-done` event of the response) the form closes and
   the page's content is read again, so chips and buttons are current. No words of its own. */
(() => {
  if (window.mbInvite) return; // a swapped list can bring its script tag again
  window.mbInvite = true;
  const sheet = () => document.getElementById("invite-sheet");
  const show = () => {
    const d = sheet();
    if (!d || d.matches(":modal")) return;
    d.removeAttribute("open");
    d.showModal();
    d.querySelector("#invite-q")?.focus();
  };
  // Plain links to the form (header actions, banners) open it over the page too.
  document.addEventListener("click", (e) => {
    const a = e.target.closest?.("a[href*='/invite?']:not([hx-get])");
    if (!a || !window.htmx || e.defaultPrevented || e.button || e.metaKey || e.ctrlKey || e.shiftKey) return;
    e.preventDefault();
    window.htmx.ajax("GET", a.href, { source: a, target: "#invite-slot", select: "#invite-sheet", swap: "innerHTML ignoreTitle:true" });
  });
  document.addEventListener("htmx:afterSettle", () => {
    if (document.querySelector("#invite-slot #invite-sheet")) show();
  });
  document.addEventListener("invite-done", async () => {
    sheet()?.close();
    // shortcut: reads the whole page again and takes its <main>; give a list its own fragment if this is slow.
    const answer = await fetch(location.href, { credentials: "same-origin" });
    if (!answer.ok) return;
    const fresh = new DOMParser().parseFromString(await answer.text(), "text/html").getElementById("main");
    const main = document.getElementById("main");
    if (!fresh || !main) return;
    main.replaceChildren(...fresh.childNodes);
    window.htmx?.process(main);
  });
  document.addEventListener(
    "close",
    (e) => {
      if (e.target.id === "invite-sheet") document.getElementById("invite-slot")?.replaceChildren();
    },
    true,
  );
})();
