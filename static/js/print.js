// Loaded only beside the print forms, so other pages do not pay for it. Running twice is harmless: the second
// listener sees the submit already prevented.
// 045 FR-010: the viewer cannot save the answer of a POST (nothing to fetch again), so a form that opens a new tab
// fetches its PDF and shows it from memory. Anything else (the card batches page, a refusal) is posted as before.
// On `window`: after the page's own submit handlers have had their say.
window.addEventListener("submit", (e) => {
  const form = e.target, by = e.submitter;
  const to = (name) => by?.getAttribute("form" + name) ?? form.getAttribute(name);
  if (e.defaultPrevented || to("method") !== "post" || to("target") !== "_blank") return;
  const tab = open("", "_blank");
  if (!tab) return;
  e.preventDefault();
  const action = to("action"), body = new URLSearchParams(new FormData(form, by));
  fetch(action, { method: "POST", body })
    .then(async (answer) => {
      if (answer.headers.get("content-type") !== "application/pdf") throw answer;
      tab.location.replace(URL.createObjectURL(await answer.blob()));
    })
    .catch(() => {
      const again = tab.document.createElement("form");
      again.method = "post";
      again.action = new URL(action, location.href);
      for (const [name, value] of body) again.append(Object.assign(tab.document.createElement("input"), { type: "hidden", name, value }));
      tab.document.documentElement.append(again);
      HTMLFormElement.prototype.submit.call(again);
    });
});
