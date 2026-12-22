// The School page's filter (033 FR-007): narrows the list as the person types. Matching follows
// crates/arabic `normalise`, which wrote each row's data-key.
(() => {
  const input = document.getElementById("school-filter");
  if (!input) return;
  const fold = (s) =>
    s.toLowerCase()
      .replace(/[\u064B-\u065F\u0670\u0640]/g, "")
      .replace(/[أإآٱ]/g, "ا")
      .replace(/[ىیئ]/g, "ي")
      .replace(/ة/g, "ه")
      .replace(/ؤ/g, "و")
      .replace(/ک/g, "ك")
      .replace(/\s+/g, " ")
      .trim();
  const sections = [...document.querySelectorAll(".school-section")];
  const favourites = document.querySelector("[data-school-favourites]");
  const none = document.querySelector(".school-none");
  let opened = null;
  input.closest(".school-filter").hidden = false;
  input.addEventListener("input", () => {
    const needle = fold(input.value);
    if (needle && !opened) opened = sections.map((s) => s.open);
    let found = false;
    sections.forEach((section, i) => {
      let any = false;
      for (const row of section.querySelectorAll("[data-key]")) {
        row.hidden = !row.dataset.key.includes(needle);
        any ||= !row.hidden;
      }
      section.hidden = !any;
      found ||= any;
      section.open = needle ? any : opened ? opened[i] : section.open;
    });
    if (!needle) opened = null;
    if (favourites) favourites.hidden = !!needle;
    none.hidden = found;
  });
})();
